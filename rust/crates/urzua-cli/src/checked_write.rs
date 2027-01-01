//! The one way a command writes a repository file for someone.
//!
//! [`Writer::check`] judges the path as named and the file its links lead to, and
//! refuses a file outside the repository. Only it makes a [`Target`], and a
//! `Target` is the only thing here that writes, at the place that was judged.
//! `tests/checked_writes_integration.rs` fails on a writer that goes round it.

use std::io;
use std::path::{Path, PathBuf};

use urzua_core::authority::AuthorityDecl;
use urzua_core::fix::Attestation;

use crate::repo_path;

/// Who writes, and the `authority` table that says whether they may.
#[derive(Clone, Copy)]
pub(crate) struct Writer<'a> {
    root: &'a Path,
    authority: Option<&'a AuthorityDecl>,
    attestation: Option<&'a Attestation>,
}

impl<'a> Writer<'a> {
    /// A writer that cannot say who runs it, so every gate refuses it.
    pub(crate) fn unattested(root: &'a Path, authority: Option<&'a AuthorityDecl>) -> Writer<'a> {
        Writer {
            root,
            authority,
            attestation: None,
        }
    }

    pub(crate) fn attested(
        root: &'a Path,
        authority: Option<&'a AuthorityDecl>,
        attestation: &'a Attestation,
    ) -> Writer<'a> {
        Writer {
            root,
            authority,
            attestation: Some(attestation),
        }
    }

    /// The file `path` (absolute, or relative to the repository root) writes, or
    /// why it may not be written. It need not exist.
    pub(crate) fn check(&self, path: &Path) -> Result<Target, String> {
        let named = self.root.join(path);
        let mut names = repo_path::written_names(self.root, &named, repo_path::HOPS);
        self.judge(&named, &names)?;
        let real = urzua_io::confine_to_root(self.root, &named)?;
        names = vec![self.below_root(&real)?];
        self.judge(&named, &names)?;
        Ok(Target {
            place: Place::Repository(self.root.to_path_buf()),
            named,
            real,
        })
    }

    /// [`Writer::check`] for the configuration file a caller names, relative to
    /// the working directory: it may be their own file outside the repository,
    /// but not one that a link of the repository leads out to.
    pub(crate) fn check_config(&self, path: &Path) -> Result<Target, String> {
        let named = repo_path::absolute(path);
        match repo_path::callers_own(self.root, &named) {
            Some(real) => Ok(Target {
                place: Place::CallersOwn(self.root.to_path_buf()),
                named,
                real,
            }),
            None => self.check(&named),
        }
    }

    /// [`Writer::check`] for a path that is renamed from or to. A rename changes
    /// the entry in its folder and not the file a link there leads to, so the
    /// entry's own place is judged as well.
    pub(crate) fn check_entry(&self, path: &Path) -> Result<Entry, String> {
        let target = self.check(path)?;
        let at = target.named.parent().zip(target.named.file_name());
        let (folder, name) = at.ok_or_else(|| format!("{} names no file", path.display()))?;
        let entry = urzua_io::confine_to_root(self.root, folder)?.join(name);
        self.judge(&target.named, &[self.below_root(&entry)?])?;
        Ok(Entry(entry))
    }

    fn judge(&self, named: &Path, names: &[PathBuf]) -> Result<(), String> {
        let shown = repo_path::shown(self.root, named);
        let refusal = |at: &PathBuf| {
            let why =
                urzua_core::authority::path_gate_refusal(self.authority, at, self.attestation)?;
            Some(if *at == shown {
                why
            } else {
                format!("{why}; '{}' leads to that file", shown.display())
            })
        };
        names.iter().find_map(refusal).map_or(Ok(()), Err)
    }

    fn below_root(&self, real: &Path) -> Result<PathBuf, String> {
        let root = self.root.canonicalize().map_err(|e| e.to_string())?;
        let rel = real.strip_prefix(&root).map_err(|e| e.to_string())?;
        Ok(rel.to_path_buf())
    }
}

enum Place {
    Repository(PathBuf),
    /// The caller's own file, outside the repository at this path.
    CallersOwn(PathBuf),
}

/// A file that was judged and may be written.
pub(crate) struct Target {
    place: Place,
    named: PathBuf,
    real: PathBuf,
}

impl Target {
    /// Replaces the file, making the folders it needs.
    pub(crate) fn replace(&self, text: &str) -> io::Result<()> {
        self.still_there()?;
        if let Some(folder) = self.real.parent() {
            urzua_io::create_folders(folder).map_err(|e| not_made(folder, &e))?;
        }
        urzua_io::write_atomic_at(&self.real, text)
    }

    /// Writes a file that must not exist yet, making the folders it needs.
    /// `create_new` is atomic: a separate `exists()` check would let a concurrent
    /// run for the same name replace this one's file.
    pub(crate) fn create(&self, text: &str) -> io::Result<()> {
        use std::io::Write as _;
        self.still_there()?;
        if let Some(folder) = self.real.parent() {
            std::fs::create_dir_all(folder).map_err(|e| not_made(folder, &e))?;
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.real)?
            .write_all(text.as_bytes())
    }

    /// Refuses when the path no longer leads to the file that was judged.
    fn still_there(&self) -> io::Result<()> {
        let now = match &self.place {
            Place::Repository(root) => urzua_io::confine_to_root(root, &self.named),
            Place::CallersOwn(root) => repo_path::callers_own(root, &self.named)
                .ok_or_else(|| "it is no longer the caller's own file".to_string()),
        }
        .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;
        if now == self.real {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the path leads to another file than the one that was checked; nothing was written",
        ))
    }
}

/// Of a kind of its own, so that no caller reads it as the file being there already.
fn not_made(folder: &Path, e: &io::Error) -> io::Error {
    io::Error::other(format!("could not create {}: {e}", folder.display()))
}

/// A folder entry that was judged and may be renamed from or to.
pub(crate) struct Entry(PathBuf);

impl Entry {
    /// Renames the entry, never over one that exists.
    pub(crate) fn rename_to(&self, to: &Entry) -> io::Result<()> {
        if std::fs::symlink_metadata(&to.0).is_ok() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        std::fs::rename(&self.0, &to.0)?;
        urzua_io::entry_changed(&self.0);
        urzua_io::entry_changed(&to.0);
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn repo(name: &str) -> Dir {
        let at = std::env::temp_dir().join(format!("urzua-target-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        for d in ["repo/docs", "repo/shared", "out"] {
            std::fs::create_dir_all(at.join(d)).unwrap();
        }
        Dir(at.canonicalize().unwrap())
    }

    #[test]
    fn a_target_is_not_written_once_its_path_leads_elsewhere() {
        for to in ["repo/shared", "out"] {
            let d = repo("moved");
            let (root, docs) = (d.0.join("repo"), d.0.join("repo/docs"));
            let writer = Writer::unattested(&root, None);
            let file = writer.check(Path::new("docs/a.md")).unwrap();
            let own = writer.check_config(&d.0.join("out/c.yaml")).unwrap();
            std::fs::remove_dir(&docs).unwrap();
            symlink(d.0.join(to), &docs).unwrap();
            assert!(file.replace("x").is_err());
            assert!(file.create("x").is_err());
            assert!(!d.0.join(to).join("a.md").exists());
            own.replace("x").unwrap();
            symlink("../shared/b.md", d.0.join("out/b.yaml")).unwrap();
            assert!(writer.check_config(&d.0.join("out/b.yaml")).is_err());
        }
    }

    #[test]
    fn a_renamed_entry_is_judged_where_its_folder_leads() {
        let d = repo("entry");
        let root = d.0.join("repo");
        let authority: yaml_serde::Value = yaml_serde::from_str(
            "deciders:\n  leads: {logins: [lead]}\ngates:\n  - {paths: [shared], by: leads}\n",
        )
        .unwrap();
        let authority = AuthorityDecl::from_value(&authority).unwrap();
        let writer = Writer::unattested(&root, Some(&authority));
        symlink("../shared", root.join("docs/in")).unwrap();
        std::fs::write(root.join("docs/real.md"), "x").unwrap();
        symlink("../docs/real.md", root.join("shared/l.md")).unwrap();
        let link = Path::new("docs/in/l.md");
        assert!(writer.check(link).is_ok());
        assert!(writer.check_entry(link).is_err());
        assert!(writer.check_entry(Path::new("docs/real.md")).is_ok());
    }
}
