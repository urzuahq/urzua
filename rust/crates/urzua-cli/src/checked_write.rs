//! The one way a command writes a repository file for someone.
//!
//! [`Writer::check`] judges the path as named and the file its links lead to, and
//! refuses a file outside the repository or in a git directory. Besides the gates
//! of the configuration a command runs under it asks those of the repository's
//! default configuration ([`repository_gates`]). Only it makes a [`Target`], and a
//! `Target` is the only thing here that writes, at the place that was judged.
//! `tests/checked_writes_integration.rs` fails on a writer that goes round it.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use urzua_core::authority::AuthorityDecl;
use urzua_core::config::Config;
use urzua_core::fix::Attestation;

use crate::discovery::default_config_path;
use crate::{git_dir, repo_path};

/// The repository's default configuration, whose gates bind a command that runs
/// under another one too. `None` when it has none, and the reason when it does
/// not load: what it gates is then unknown.
fn repository_gates(root: &Path) -> Result<Option<Arc<Config>>, String> {
    type Read = (String, Result<Arc<Config>, String>);
    static LAST: Mutex<Option<Read>> = Mutex::new(None);
    let path = default_config_path(root);
    let unknown = |why: String| {
        format!(
            "refused: the repository's {} does not load, so which paths it gates is unknown: {why}",
            repo_path::shown(root, &path).display()
        )
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) if std::fs::symlink_metadata(&path).is_err() => return Ok(None),
        Err(e) => return Err(unknown(e.to_string())),
    };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref().is_none_or(|(read, _)| *read != text) {
        let parsed = urzua_core::config::parse(&text);
        *last = Some((text, parsed.map(Arc::new).map_err(|e| e.to_string())));
    }
    match &last.as_ref().expect("just set").1 {
        Ok(config) => Ok(Some(config.clone())),
        Err(why) => Err(unknown(why.clone())),
    }
}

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
        self.check_with(path, repository_gates(self.root)?.as_deref())
    }

    fn check_with(&self, path: &Path, default: Option<&Config>) -> Result<Target, String> {
        let named = self.root.join(path);
        let names = repo_path::written_names(self.root, &named, repo_path::HOPS);
        self.judge(&named, &names, default)?;
        let real = urzua_io::confine_to_root(self.root, &named)?;
        self.judge(&named, &[self.below_root(&real)?], default)?;
        // A worktree may itself be kept in the git directory of its repository.
        if let Some(dir) = git_dir::holding(&real).filter(|dir| !self.root.starts_with(dir)) {
            return Err(in_git_dir(&named, &dir));
        }
        Ok(Target {
            place: Place::Repository(self.root.to_path_buf()),
            named,
            real,
        })
    }

    /// [`Writer::check`] for a file the caller names, relative to the working
    /// directory: it may be their own file outside the repository, but not one
    /// that a link of the repository leads out to.
    pub(crate) fn check_named(&self, path: &Path) -> Result<Target, String> {
        self.callers_own(path)
            .unwrap_or_else(|| self.check(&repo_path::absolute(path)))
    }

    /// [`Writer::check_named`] for a configuration file. The default one may be
    /// written although it does not load: the command that rewrites it read its
    /// gates from the text it writes.
    pub(crate) fn check_config(&self, path: &Path) -> Result<Target, String> {
        if let Some(own) = self.callers_own(path) {
            return own;
        }
        let named = repo_path::absolute(path);
        let real = |p: &Path| p.canonicalize().ok();
        let is_default =
            real(&named).is_some_and(|r| Some(r) == real(&default_config_path(self.root)));
        match repository_gates(self.root) {
            Err(_) if is_default => self.check_with(&named, None),
            gates => self.check_with(&named, gates?.as_deref()),
        }
    }

    /// [`Writer::check`] for a page in urzua's own folder, which no link of the
    /// repository leads anywhere else.
    pub(crate) fn check_own(&self, rel: &Path) -> Result<Target, String> {
        urzua_io::own_file(self.root, rel)?;
        self.check(rel)
    }

    fn callers_own(&self, path: &Path) -> Option<Result<Target, String>> {
        let named = repo_path::absolute(path);
        let real = repo_path::callers_own(self.root, &named)?;
        if real
            .file_name()
            .is_some_and(|n| git_dir::names_git(Path::new(n)))
        {
            return Some(Err(in_git_dir(&named, &real)));
        }
        if let Some(dir) = git_dir::holding(&real) {
            return Some(Err(in_git_dir(&named, &dir)));
        }
        Some(Ok(Target {
            place: Place::CallersOwn(self.root.to_path_buf()),
            named,
            real,
        }))
    }

    /// Whether the record at `rel` may be moved to `status` under the default
    /// configuration, whose own record type for that path says so.
    pub(crate) fn check_status(&self, rel: &Path, status: &str) -> Result<(), String> {
        let Some(default) = repository_gates(self.root)? else {
            return Ok(());
        };
        default
            .record_types
            .iter()
            .filter(|(_, t)| crate::discovery::type_governs(t, rel))
            .find_map(|(name, _)| {
                urzua_core::authority::status_gate_refusal(
                    default.authority.as_ref(),
                    (name, status),
                    self.attestation,
                )
            })
            .map_or(Ok(()), |why| Err(self.of_default(why)))
    }

    fn of_default(&self, why: String) -> String {
        let path = default_config_path(self.root);
        let shown = repo_path::shown(self.root, &path);
        format!("{why} (a gate of the repository's {})", shown.display())
    }

    /// [`Writer::check`] for a path that is renamed from or to. A rename changes
    /// the entry in its folder and not the file a link there leads to, so the
    /// entry's own place is judged as well.
    pub(crate) fn check_entry(&self, path: &Path) -> Result<Entry, String> {
        let target = self.check(path)?;
        let at = target.named.parent().zip(target.named.file_name());
        let (folder, name) = at.ok_or_else(|| format!("{} names no file", path.display()))?;
        let entry = urzua_io::confine_to_root(self.root, folder)?.join(name);
        let default = repository_gates(self.root)?;
        self.judge(
            &target.named,
            &[self.below_root(&entry)?],
            default.as_deref(),
        )?;
        Ok(Entry(entry))
    }

    fn judge(
        &self,
        named: &Path,
        names: &[PathBuf],
        default: Option<&Config>,
    ) -> Result<(), String> {
        let shown = repo_path::shown(self.root, named);
        if let Some(at) = names.iter().find(|at| git_dir::names_git(at)) {
            return Err(in_git_dir(&shown, at));
        }
        let gated = |authority, at: &PathBuf| {
            let why = urzua_core::authority::path_gate_refusal(authority, at, self.attestation)?;
            Some(if *at == shown {
                why
            } else {
                format!("{why}; '{}' leads to that file", shown.display())
            })
        };
        let refusal = |at: &PathBuf| {
            gated(self.authority, at).or_else(|| {
                let why = gated(default?.authority.as_ref(), at)?;
                Some(self.of_default(why))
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

fn in_git_dir(named: &Path, at: &Path) -> String {
    format!(
        "refused: '{}' is inside the git directory ({}), where urzua writes no file for anyone",
        named.display(),
        at.display()
    )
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
        // A terminal, a pipe or `/dev/null` is written to, not replaced.
        let special = |m: std::fs::Metadata| !m.is_file() && !m.is_dir();
        if std::fs::metadata(&self.named).is_ok_and(special) {
            return std::fs::write(&self.named, text);
        }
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
