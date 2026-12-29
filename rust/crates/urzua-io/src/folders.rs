//! The folders in which a command made, renamed or removed an entry, synced before
//! it reports.
//!
//! A rename is an entry in a folder, so syncing the file alone does not put it on disk.
//! One process is one command here, so the folders are kept per process: every
//! writer adds its own, and the one place a report is printed syncs them.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

static FOLDERS: Mutex<Folders> = Mutex::new(Folders {
    changed: BTreeSet::new(),
    failed: BTreeMap::new(),
});

fn folders() -> MutexGuard<'static, Folders> {
    FOLDERS.lock().unwrap_or_else(|e| e.into_inner())
}

struct Folders {
    changed: BTreeSet<PathBuf>,
    /// The first error of each folder. The system may report a write error to one
    /// sync only, so a later sync that succeeds does not take it back.
    failed: BTreeMap<PathBuf, io::Error>,
}

impl Folders {
    fn sync(&mut self, sync: impl Fn(&Path) -> io::Result<()>) {
        for folder in std::mem::take(&mut self.changed) {
            if let Err(e) = sync(&folder) {
                self.failed.entry(folder.clone()).or_insert(e);
                self.changed.insert(folder);
            }
        }
    }
}

/// Notes that the entry `path` was made, renamed or removed, so the folder that
/// holds it is synced. The first time, a command that holds the lock also removes
/// from the folder the temporary files a stopped command left.
pub fn entry_changed(path: &Path) {
    let folder = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    let mut noted = folders();
    if !noted.changed.contains(folder) {
        noted.changed.insert(folder.to_path_buf());
        crate::lock::tidy(folder);
    }
}

/// `create_dir_all`, noting each folder it makes as an entry of the one above.
pub fn create_folders(folder: &Path) -> io::Result<()> {
    let missing: Vec<&Path> = folder
        .ancestors()
        .take_while(|f| !f.as_os_str().is_empty() && !f.exists())
        .collect();
    let made = std::fs::create_dir_all(folder);
    missing
        .into_iter()
        .filter(|f| f.is_dir())
        .for_each(entry_changed);
    made
}

/// Syncs each folder changed since the last call, once. One that fails is tried
/// again by the next call, and [`folders_not_synced`] names it either way.
///
/// Only Unix can sync a folder; elsewhere this does nothing.
pub fn sync_folders() {
    folders().sync(sync_folder);
}

/// [`sync_folders`], and every folder of which a sync has failed since the last
/// call of this, with its first error.
pub fn folders_not_synced() -> Vec<(PathBuf, io::Error)> {
    let mut folders = folders();
    folders.sync(sync_folder);
    std::mem::take(&mut folders.failed).into_iter().collect()
}

#[cfg(unix)]
fn sync_folder(folder: &Path) -> io::Result<()> {
    let opened = match std::fs::File::open(folder) {
        // Removed since; that is an entry of the folder above.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        opened => opened?,
    };
    let synced = opened.sync_all();
    note_for_tests(folder, &synced);
    match synced {
        Err(e) if has_no_folder_sync(&e) => Ok(()),
        synced => synced,
    }
}

#[cfg(not(unix))]
fn sync_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}

/// Whether the error says that the file system cannot sync a folder at all, which
/// is a property of the disk and not a failure of this command.
#[cfg(unix)]
fn has_no_folder_sync(e: &io::Error) -> bool {
    // ENOTTY, EINVAL, ENOTSUP and EOPNOTSUPP, whose numbers differ by system.
    #[cfg(target_os = "linux")]
    const NUMBERS: &[i32] = &[22, 25, 95];
    #[cfg(not(target_os = "linux"))]
    const NUMBERS: &[i32] = &[22, 25, 45, 102];
    e.kind() == io::ErrorKind::Unsupported || e.raw_os_error().is_some_and(|n| NUMBERS.contains(&n))
}

/// Adds a line for each sync made to the file `URZUA_SYNC_LOG_FOR_TESTS` names, in
/// a build with the `test-seams` feature, which only `cargo test` turns on: no
/// reader can see otherwise whether a folder was synced or only opened.
#[cfg(unix)]
fn note_for_tests(folder: &Path, synced: &io::Result<()>) {
    if !cfg!(feature = "test-seams") {
        return;
    }
    if let Some(log) = std::env::var_os("URZUA_SYNC_LOG_FOR_TESTS") {
        use std::io::Write as _;
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .expect("the sync log opens");
        writeln!(log, "{} {}", folder.display(), synced.is_ok()).expect("the sync log is written");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn changed(names: &[&str]) -> Folders {
        Folders {
            changed: names.iter().map(PathBuf::from).collect(),
            failed: BTreeMap::new(),
        }
    }

    #[test]
    fn a_failure_is_kept_with_its_first_error_when_the_second_try_succeeds() {
        let mut folders = changed(&["a", "b"]);
        let asked = RefCell::new(Vec::new());
        let sync = |fails: Option<&'static str>| {
            let asked = &asked;
            move |folder: &Path| {
                asked.borrow_mut().push(folder.display().to_string());
                match fails {
                    Some(why) if folder == Path::new("b") => Err(io::Error::other(why)),
                    _ => Ok(()),
                }
            }
        };
        folders.sync(sync(Some("first")));
        folders.sync(sync(Some("second")));
        folders.sync(sync(None));
        folders.sync(sync(None));
        assert_eq!(asked.into_inner(), ["a", "b", "b", "b"]);
        let failed: Vec<_> = folders
            .failed
            .iter()
            .map(|(f, e)| (f.display().to_string(), e.to_string()))
            .collect();
        assert_eq!(failed, [("b".to_string(), "first".to_string())]);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_system_without_a_folder_sync_is_no_failure_and_a_disk_error_is() {
        let not_supported = if cfg!(target_os = "linux") { 95 } else { 45 };
        for number in [22, 25, not_supported] {
            assert!(has_no_folder_sync(&io::Error::from_raw_os_error(number)));
        }
        // EIO, EACCES, ENOSPC.
        for number in [5, 13, 28] {
            assert!(!has_no_folder_sync(&io::Error::from_raw_os_error(number)));
        }
    }

    #[test]
    fn every_folder_made_is_an_entry_of_the_one_above_and_an_existing_one_is_not() {
        let base = std::env::temp_dir().join(format!("urzua-io-made-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        create_folders(&base.join("a/b")).unwrap();
        create_folders(&base.join("a/b")).unwrap();
        // Other tests of this process note folders too, so only these are read.
        let mine: Vec<PathBuf> = folders()
            .changed
            .iter()
            .filter_map(|f| Some(f.strip_prefix(&base).ok()?.to_path_buf()))
            .collect();
        assert_eq!(mine, [PathBuf::new(), PathBuf::from("a")]);
        std::fs::remove_dir_all(&base).unwrap();
        assert!(sync_folder(&base).is_ok(), "a folder that is gone");
    }
}
