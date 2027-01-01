//! The one way a command writes a repository file for someone.
//!
//! [`Writer::check`] judges the path as named and the file its links lead to, and
//! refuses a file outside the repository or in a git directory. Besides the gates
//! of the configuration a command runs under it asks those of the repository's
//! default configuration ([`repository_gates`]), its status gates at each write
//! ([`Target::judge`]). Only it makes a [`Target`], and a
//! `Target` is the only thing here that writes, at the place that was judged.
//! `tests/checked_writes_integration.rs` fails on a writer that goes round it.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use urzua_core::authority::{same_status, status_gate_refusal, AuthorityDecl};
use urzua_core::config::{Config, RecordTypeConfig, RelationRole};
use urzua_core::fix::Attestation;
use urzua_core::record::Record;
use urzua_core::rules::relation_field_name;

use crate::discovery::default_config_path;
use crate::{git_dir, repo_path};

/// Why the gates of the repository's default configuration are not known.
struct Unknown {
    why: String,
    /// The text git keeps of a configuration that is gone from the working tree.
    kept: Option<String>,
}

fn loaded(text: String) -> Result<Arc<Config>, String> {
    type Read = (String, Result<Arc<Config>, String>);
    static LAST: Mutex<Option<Read>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref().is_none_or(|(read, _)| *read != text) {
        let parsed = urzua_core::config::parse(&text);
        *last = Some((text, parsed.map(Arc::new).map_err(|e| e.to_string())));
    }
    last.as_ref().expect("just set").1.clone()
}

/// The repository's default configuration, whose gates bind a command that runs
/// under another one too. `None` only when there is none: no file, and none that
/// git tracks.
fn repository_gates(root: &Path) -> Result<Option<Arc<Config>>, Unknown> {
    let path = default_config_path(root);
    let shown = repo_path::shown(root, &path);
    let unknown = |why: String| Unknown {
        why: format!(
            "refused: what the repository's {} gates is unknown: {why}",
            shown.display()
        ),
        kept: None,
    };
    let does_not_load = |e: String| unknown(format!("it does not load: {e}"));
    match std::fs::read_to_string(&path) {
        Ok(text) => return loaded(text).map(Some).map_err(does_not_load),
        Err(e) if std::fs::symlink_metadata(&path).is_ok() => {
            return Err(does_not_load(e.to_string()))
        }
        Err(_) => {}
    }
    let folder = path.parent().unwrap_or(root);
    if std::fs::symlink_metadata(folder).is_ok() && !folder.is_dir() {
        return Err(unknown(format!(
            "{} is not a folder, or is a link that leads to none; repair or remove it",
            repo_path::shown(root, folder).display()
        )));
    }
    match git_dir::kept_copy(root, &path).map_err(unknown)? {
        None => Ok(None),
        Some(copy) => Err(Unknown {
            kept: copy.text,
            ..unknown(format!(
                "git tracks it and it is not in the working tree. Restore it with `{}`, or commit its deletion if the repository is to have none",
                copy.restore
            ))
        }),
    }
}

/// Who writes, and the `authority` table that says whether they may.
#[derive(Clone, Copy)]
pub(crate) struct Writer<'a> {
    root: &'a Path,
    authority: Option<&'a AuthorityDecl>,
    attestation: Option<&'a Attestation>,
    /// The run makes the default configuration again, so one that is gone from
    /// the working tree is judged by the copy git keeps.
    remakes_default: bool,
}

impl<'a> Writer<'a> {
    /// A writer that cannot say who runs it, so every gate refuses it.
    pub(crate) fn unattested(root: &'a Path, authority: Option<&'a AuthorityDecl>) -> Writer<'a> {
        Writer {
            root,
            authority,
            attestation: None,
            remakes_default: false,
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
            remakes_default: false,
        }
    }

    /// The writer of `init`, which makes the configuration at `config_path`.
    pub(crate) fn initial(root: &'a Path, config_path: &Path) -> Writer<'a> {
        let at = |p: &Path| repo_path::follow(&repo_path::absolute(p), repo_path::HOPS);
        let made = at(config_path);
        Writer {
            remakes_default: made.is_some() && made == at(&default_config_path(root)),
            ..Writer::unattested(root, None)
        }
    }

    fn default_gates(&self) -> Result<Option<Arc<Config>>, String> {
        match repository_gates(self.root) {
            Ok(default) => Ok(default),
            Err(Unknown {
                kept: Some(text), ..
            }) if self.remakes_default => loaded(text).map(Some).map_err(|e| {
                format!("refused: the configuration git tracks does not load, so what it gates is unknown: {e}; commit its deletion first")
            }),
            Err(unknown) => Err(unknown.why),
        }
    }

    /// The file `path` (absolute, or relative to the repository root) writes, or
    /// why it may not be written. It need not exist.
    pub(crate) fn check(&self, path: &Path) -> Result<Target, String> {
        self.check_with(path, self.default_gates()?)
    }

    fn check_with(&self, path: &Path, default: Option<Arc<Config>>) -> Result<Target, String> {
        let named = self.root.join(path);
        let names = repo_path::written_names(self.root, &named, repo_path::HOPS);
        self.judge(&named, &names, default.as_deref())?;
        let real = urzua_io::confine_to_root(self.root, &named)?;
        let below = self.below_root(&real)?;
        self.judge(&named, std::slice::from_ref(&below), default.as_deref())?;
        // A worktree may itself be kept in the git directory of its repository.
        if let Some(dir) = git_dir::holding(&real).filter(|dir| !self.root.starts_with(dir)) {
            return Err(in_git_dir(&named, &dir));
        }
        Ok(Target {
            status: self.status_judge(default, names, below),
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
        match self.default_gates() {
            Err(_) if is_default => self.check_with(&named, None),
            gates => self.check_with(&named, gates?),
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
            status: None,
            place: Place::CallersOwn(self.root.to_path_buf()),
            named,
            real,
        }))
    }

    fn status_judge(
        &self,
        default: Option<Arc<Config>>,
        mut names: Vec<PathBuf>,
        real: PathBuf,
    ) -> Option<StatusJudge> {
        let default =
            default.filter(|c| c.authority.as_ref().is_some_and(|a| a.has_status_gate()))?;
        if !names.contains(&real) {
            names.push(real);
        }
        Some(StatusJudge {
            default,
            by: self.attestation.cloned(),
            names,
        })
    }

    /// [`Writer::check`] for a path that is renamed from or to. A rename changes
    /// the entry in its folder and not the file a link there leads to, so the
    /// entry's own place is judged as well.
    pub(crate) fn check_entry(&self, path: &Path) -> Result<Entry, String> {
        let target = self.check(path)?;
        let at = target.named.parent().zip(target.named.file_name());
        let (folder, name) = at.ok_or_else(|| format!("{} names no file", path.display()))?;
        let entry = urzua_io::confine_to_root(self.root, folder)?.join(name);
        let default = self.default_gates()?;
        self.judge(
            &target.named,
            &[self.below_root(&entry)?],
            default.as_deref(),
        )?;
        let below = self.below_root(&entry)?;
        let status = self.status_judge(default, repo_path::names(self.root, &target.named), below);
        Ok(Entry { at: entry, status })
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
                Some(of_default(why))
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

fn of_default(why: String) -> String {
    format!("{why} (a gate of the repository's .urzua/config.yaml)")
}

/// The status gates of the default configuration over the names a file has.
struct StatusJudge {
    default: Arc<Config>,
    by: Option<Attestation>,
    names: Vec<PathBuf>,
}

/// A record's status as one type of the default configuration reads it.
enum Status {
    /// There is no such record yet, or it cannot be read.
    Unmade,
    /// The text has no header, or its header has no status.
    Absent,
    /// The header is there and cannot be read.
    Unreadable,
    Is(String),
}

impl StatusJudge {
    /// The types of the default configuration that govern one of the names.
    fn types(&self) -> impl Iterator<Item = (&String, &RecordTypeConfig)> {
        let governs = |t: &RecordTypeConfig| self.names.iter().any(|n| t.governs_path(n));
        self.default
            .record_types
            .iter()
            .filter(move |(_, t)| governs(t))
    }

    fn status(&self, (name, t): (&String, &RecordTypeConfig), text: Option<&str>) -> Status {
        let Some(text) = text else {
            return Status::Unmade;
        };
        let Ok(model) = crate::discovery::resolved_model(name, t) else {
            return Status::Unreadable;
        };
        let (at, prefix) = (self.names[0].clone(), t.id_prefix(name));
        let record =
            Record::parse_with_model(at, name.clone(), text, t.header_shape, prefix, &model);
        let field = relation_field_name(&self.default, name, RelationRole::Status);
        let opens = text.trim_start_matches('\u{feff}').starts_with("---");
        match urzua_core::authority::gate_status(&record.header, field) {
            Some(status) => Status::Is(status.to_string()),
            None if record.header.is_unreadable()
                && (opens || record.header.parse_error.is_some()) =>
            {
                Status::Unreadable
            }
            None => Status::Absent,
        }
    }

    fn ask(&self, name: &str, to: &str) -> Option<String> {
        let authority = self.default.authority.as_ref()?;
        if self.by.is_some() {
            return status_gate_refusal(Some(authority), (name, to), self.by.as_ref());
        }
        let gate = authority.status_gates(name, to).next()?;
        Some(format!(
            "refused: '{to}' is under the status gate {}: only group '{}' ({}) may move a record there, and this command takes no attestation, so one of them makes the change by hand",
            gate.describe(),
            gate.by,
            authority.logins(gate).join(", ")
        ))
    }

    /// Why the file may not go from `old` to `new`, each `None` where there is
    /// no file. `before` names what `old` was read under.
    fn refusal(&self, before: &StatusJudge, old: Option<&str>, new: &str) -> Option<String> {
        let authority = self.default.authority.as_ref()?;
        self.types().find_map(|(name, t)| {
            let was = match before.types().any(|(n, _)| n == name) {
                true => self.status((name, t), old),
                false => Status::Unmade,
            };
            let ask = |to: &str| self.ask(name, to);
            match (was, self.status((name, t), Some(new))) {
                (Status::Is(was), Status::Is(now)) if same_status(&was, &now) => None,
                (_, Status::Is(now)) => ask(&now),
                // No reader of the default configuration sees a status move.
                (Status::Absent, _)
                | (Status::Unreadable, _)
                | (Status::Unmade, Status::Absent | Status::Unmade) => None,
                // Nobody can say which status this is, so it may be any.
                (Status::Is(_), _) | (Status::Unmade, Status::Unreadable) => {
                    let gates = authority.gates.iter();
                    gates
                        .filter(|g| g.record_type.as_ref() == Some(name))
                        .flat_map(|g| &g.to)
                        .find_map(|to| ask(to))
                        .map(|why| format!("the text to write has no status that can be read, so every gate on one is asked: {why}"))
                }
            }
        })
        .map(of_default)
    }
}

/// What each judged file held before this process first replaced it: putting that
/// back undoes a write and moves no status.
static KEPT: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());

fn denied(why: String) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, why)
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
    status: Option<StatusJudge>,
    place: Place,
    named: PathBuf,
    real: PathBuf,
}

impl Target {
    /// Whether `text` may be written here: a status gate of the repository's
    /// default configuration is asked when it changes the record's status, or
    /// makes a record that has one. [`Target::replace`] and [`Target::create`]
    /// ask too; a command that writes several files asks for each one first.
    pub(crate) fn judge(&self, text: &str) -> Result<(), String> {
        let Some(judge) = &self.status else {
            return Ok(());
        };
        if KEPT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&self.real)
            == Some(&text.to_string())
        {
            return Ok(());
        }
        let old = std::fs::read(&self.real).ok();
        let old = old.as_deref().map(String::from_utf8_lossy);
        judge
            .refusal(judge, old.as_deref(), text)
            .map_or(Ok(()), Err)
    }

    /// Replaces the file, making the folders it needs.
    pub(crate) fn replace(&self, text: &str) -> io::Result<()> {
        self.judge(text).map_err(denied)?;
        if self.status.is_some() {
            if let Ok(old) = std::fs::read_to_string(&self.real) {
                let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
                kept.entry(self.real.clone()).or_insert(old);
            }
        }
        self.replace_resolved(text)
    }

    /// [`Target::replace`] for `fix --conflicts` alone, with no status gate asked.
    /// The status is one side's, decided there, and a gate would refuse an honest merge.
    pub(crate) fn replace_resolved(&self, text: &str) -> io::Result<()> {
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
        self.judge(text).map_err(denied)?;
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
pub(crate) struct Entry {
    at: PathBuf,
    status: Option<StatusJudge>,
}

impl Entry {
    /// Whether the file may have the name `to`: one that no record type governed
    /// before is a record that is made.
    pub(crate) fn judge(&self, to: &Entry) -> Result<(), String> {
        let (Some(from), Some(judge)) = (&self.status, &to.status) else {
            return Ok(());
        };
        let Ok(bytes) = std::fs::read(&self.at) else {
            return Ok(());
        };
        let text = String::from_utf8_lossy(&bytes);
        judge.refusal(from, Some(&text), &text).map_or(Ok(()), Err)
    }

    /// Renames the entry, never over one that exists.
    pub(crate) fn rename_to(&self, to: &Entry) -> io::Result<()> {
        self.judge(to).map_err(denied)?;
        if std::fs::symlink_metadata(&to.at).is_ok() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        std::fs::rename(&self.at, &to.at)?;
        urzua_io::entry_changed(&self.at);
        urzua_io::entry_changed(&to.at);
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

    /// A record whose default type reads `State`, of which `Accepted` is gated.
    const GATED: &str = "schema_version: 2
record_types:
  adr:
    dir: docs
    prefix: ADR
    header_shape: yaml-frontmatter
    required_fields: [State]
    relation_fields: {status: State}
    statuses: {values: [Proposed, Accepted, Rejected]}
authority:
  deciders:
    leads: {logins: [lead]}
  gates:
    - {type: adr, to: [Accepted], by: leads}
";

    fn text(state: &str) -> String {
        format!("---\nState: {state}\nStatus: Proposed\n---\n# ADR-1: a\n")
    }

    fn gated(name: &str) -> (Dir, PathBuf) {
        let d = repo(name);
        let root = d.0.join("repo");
        std::fs::create_dir(root.join(".urzua")).unwrap();
        std::fs::write(root.join(".urzua/config.yaml"), GATED).unwrap();
        symlink("../docs/a.md", root.join("shared/link.txt")).unwrap();
        (d, root)
    }

    #[test]
    fn a_write_that_moves_a_record_to_a_gated_status_is_refused_whoever_calls() {
        let (_d, root) = gated("status");
        let file = root.join("docs/a.md");
        let writer = Writer::unattested(&root, None);
        let at = |path: &str| writer.check(Path::new(path)).unwrap();
        assert!(at("docs/a.md").create(&text("Accepted")).is_err());
        assert!(!file.exists());
        at("docs/a.md").create(&text("Proposed")).unwrap();
        for path in ["docs/a.md", "shared/link.txt"] {
            for refused in ["Accepted", "' accepted '"] {
                let why = at(path).replace(&text(refused)).unwrap_err().to_string();
                assert!(why.contains("status gate"), "{path}: {why}");
            }
            at(path).replace(&text("Rejected")).unwrap();
            at(path).replace(&text("Proposed")).unwrap();
        }
        let lead = Attestation::new(
            "lead",
            urzua_core::fix::IdentitySource::GhVerified,
            urzua_core::fix::ActorKind::Human,
        );
        let person = Writer::attested(&root, None, &lead);
        let target = person.check(Path::new("docs/a.md")).unwrap();
        target.replace(&text("Accepted")).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text("Accepted"));
    }

    #[test]
    fn a_write_that_keeps_a_gated_status_or_undoes_one_passes() {
        let (_d, root) = gated("kept");
        let accepted = text("Accepted");
        std::fs::write(root.join("docs/a.md"), &accepted).unwrap();
        let writer = Writer::unattested(&root, None);
        let target = writer.check(Path::new("docs/a.md")).unwrap();
        target.replace(&(accepted.clone() + "a row\n")).unwrap();
        target.replace(&text("Rejected")).unwrap();
        assert!(target
            .replace(&(accepted.clone() + "another row\n"))
            .is_err());
        target.replace(&accepted).unwrap();
        let entry = |path: &str| writer.check_entry(Path::new(path)).unwrap();
        entry("docs/a.md").rename_to(&entry("docs/b.md")).unwrap();
        // A file no type governed becomes a record by its new name.
        std::fs::write(root.join("shared/c.md"), &accepted).unwrap();
        assert!(entry("shared/c.md").rename_to(&entry("docs/c.md")).is_err());
        assert!(!root.join("docs/c.md").exists());
    }

    #[test]
    fn a_text_whose_status_cannot_be_read_is_asked_every_status_gate() {
        let (_d, root) = gated("unread");
        let writer = Writer::unattested(&root, None);
        let at = |path: &str| writer.check(Path::new(path)).unwrap();
        let broken = "---\nState: [Accepted\n---\n";
        assert!(at("docs/a.md").create(broken).is_err());
        assert!(at("docs/a.md").create("---\nState: Accepted\n").is_err());
        std::fs::write(root.join("docs/a.md"), text("Proposed")).unwrap();
        for lost in [broken, "# no header\n", "---\nStatus: Proposed\n---\n"] {
            assert!(at("docs/a.md").replace(lost).is_err(), "{lost}");
        }
        // No header before and none after: an index, or a record already broken.
        at("docs/index.md").create("# index\n").unwrap();
        at("docs/index.md").replace("# index\n\n- a\n").unwrap();
        std::fs::write(root.join("docs/b.md"), broken).unwrap();
        at("docs/b.md")
            .replace(&(broken.to_string() + "x\n"))
            .unwrap();
    }
}
