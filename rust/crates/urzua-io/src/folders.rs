//! The folders a command's writes were renamed into, synced before it reports.
//!
//! A rename is an entry in a folder, so syncing the file alone does not put it on disk.
//! One process is one command here, so the folders are kept per process: every
//! writer adds its own, and the one place a report is printed syncs them.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static RENAMED_IN: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// Notes that `path` was renamed, so its folder is synced by [`sync_folders`].
/// The first time, a command that holds the lock also removes from the folder
/// the temporary files a stopped command left.
pub fn renamed(path: &Path) {
    let folder = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    let mut noted = RENAMED_IN.lock().unwrap_or_else(|e| e.into_inner());
    if !noted.contains(folder) {
        noted.insert(folder.to_path_buf());
        crate::lock::tidy(folder);
    }
}

/// Syncs each folder a rename was made in since the last call, once, and
/// returns the ones that could not be synced. Those are tried again by the next
/// call, so a sync between two steps of a command loses no failure.
///
/// Only Unix can sync a folder; elsewhere this does nothing.
pub fn sync_folders() -> Vec<(PathBuf, io::Error)> {
    let mut noted = RENAMED_IN.lock().unwrap_or_else(|e| e.into_inner());
    let failed = sync_each(&noted, sync_folder);
    noted.retain(|folder| failed.iter().any(|(f, _)| f == folder));
    failed
}

fn sync_each(
    folders: &BTreeSet<PathBuf>,
    sync: impl Fn(&Path) -> io::Result<()>,
) -> Vec<(PathBuf, io::Error)> {
    folders
        .iter()
        .filter_map(|folder| Some((folder.clone(), sync(folder).err()?)))
        .collect()
}

#[cfg(unix)]
fn sync_folder(folder: &Path) -> io::Result<()> {
    std::fs::File::open(folder)?.sync_all()
}

#[cfg(not(unix))]
fn sync_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn each_folder_is_synced_once_and_a_failure_names_its_folder() {
        let folders = BTreeSet::from([PathBuf::from("a"), PathBuf::from("b")]);
        let asked = RefCell::new(Vec::new());
        let failed = sync_each(&folders, |folder| {
            asked.borrow_mut().push(folder.to_path_buf());
            if folder == Path::new("b") {
                return Err(io::Error::other("refused"));
            }
            Ok(())
        });
        assert_eq!(asked.into_inner(), [PathBuf::from("a"), PathBuf::from("b")]);
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].0, Path::new("b"));
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_fails_is_tried_again_and_one_that_is_synced_is_not() {
        let base = std::env::temp_dir().join(format!("urzua-io-folders-{}", std::process::id()));
        let (there, gone) = (base.join("there"), base.join("gone"));
        std::fs::create_dir_all(&there).unwrap();
        crate::write_atomic(&there.join("a"), "a").unwrap();
        renamed(&gone.join("b"));
        // Other tests of this process note folders too, so only these are read.
        let mine = || {
            let failed = sync_folders();
            let of = |f: &Path| failed.iter().any(|(at, _)| at == f);
            (of(&there), of(&gone))
        };
        assert_eq!(mine(), (false, true));
        std::fs::remove_dir_all(&there).unwrap();
        assert_eq!(mine(), (false, true));
        std::fs::create_dir_all(&gone).unwrap();
        assert_eq!(mine(), (false, false));
        std::fs::remove_dir_all(&base).unwrap();
    }
}
