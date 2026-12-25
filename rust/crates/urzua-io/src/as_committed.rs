//! Whether what a run read from the working tree is what is committed (BUG-319).
//!
//! A git attribute can make the checkout of a file hold other content than its
//! blob (`working-tree-encoding`, `ident`, a `filter` driver), and git still calls
//! it unmodified. A judgement of what is committed must not rest on such a file.
//! The reads of a judged run go through this crate, so they are noted as they
//! happen and compared with the commit once at the end; a test
//! (`the_check_path_reads_files_in_one_place`) fails on a read that is not.
//!
//! What a checkout shows is never worked out from the attributes: git makes the
//! checkout again from the commit alone ([`Tree`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::git::GitRun;
use crate::{committed_changes, DiscoveryError, GitChanges};

const ATTRIBUTES: [&str; 3] = ["working-tree-encoding", "ident", "filter"];

/// The attributes set on each file, as `name=value` or `name`.
type Attributes = BTreeMap<PathBuf, Vec<String>>;

/// The mode and object id of every entry of a commit's tree, submodules included.
type Entries = BTreeMap<PathBuf, (String, String)>;

/// One read: the name asked for, where it is in the repository by its text, and
/// where the file is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Read {
    named: Option<PathBuf>,
    real: Real,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Real {
    At(PathBuf),
    Outside,
    Gone,
}

/// What a file was read for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    Text,
    /// Only a hash of the whole file.
    Hash,
    /// To decide whether a gate or a waiver applies.
    Decision,
}

struct Watched {
    id: u64,
    root: PathBuf,
    read: BTreeSet<Read>,
    /// The names read to decide whether a gate or a waiver applies.
    decisions: BTreeSet<PathBuf>,
    /// Read only for a hash of the whole file.
    hashed: BTreeSet<Read>,
    /// What a base commit's checkout showed where that was not its blob; `None`
    /// where it was not text.
    shown: BTreeMap<(String, PathBuf), Option<String>>,
}

static WATCHED: Mutex<Vec<Watched>> = Mutex::new(Vec::new());

fn watched() -> std::sync::MutexGuard<'static, Vec<Watched>> {
    WATCHED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Notes the reads of `root` until it is dropped.
pub struct Reads {
    id: u64,
    root: PathBuf,
    /// The run judges a commit somebody pushed: nothing in the checkout may
    /// differ from it.
    pushed: bool,
    merge_base: String,
    /// The configuration's names, which may lead out of the repository: who
    /// vouches for such a file is decided where the base's is read.
    configuration: BTreeSet<PathBuf>,
}

impl Drop for Reads {
    fn drop(&mut self) {
        watched().retain(|w| w.id != self.id);
    }
}

pub(crate) fn note(path: &Path, used: Use) {
    let mut all = watched();
    if all.is_empty() {
        return;
    }
    let real = path.canonicalize();
    for w in all.iter_mut() {
        let climbs = path
            .components()
            .any(|c| c == std::path::Component::ParentDir);
        let named = (!climbs)
            .then(|| path.strip_prefix(&w.root).ok())
            .flatten()
            .map(|p| p.components().collect::<PathBuf>());
        let real = match &real {
            Ok(real) => match real.strip_prefix(&w.root) {
                Ok(rel) => Real::At(rel.to_path_buf()),
                Err(_) => Real::Outside,
            },
            Err(_) => Real::Gone,
        };
        if named.is_none() && !matches!(real, Real::At(_)) {
            continue;
        }
        if used == Use::Decision {
            w.decisions.extend(named.clone());
        }
        let set = match used {
            Use::Hash => &mut w.hashed,
            Use::Text | Use::Decision => &mut w.read,
        };
        set.insert(Read { named, real });
    }
}

/// What a checkout of `commit` showed at `path`, where a run found that it was
/// not the committed text.
pub(crate) fn shown_at(root: &Path, commit: &str, path: &Path) -> Option<Option<String>> {
    let all = watched();
    let key = (commit.to_string(), path.to_path_buf());
    all.iter()
        .find(|w| w.root == root)
        .and_then(|w| w.shown.get(&key).cloned())
}

/// A file a run read that is not as committed, and why it cannot be judged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAsCommitted {
    pub path: PathBuf,
    pub why: String,
}

impl Reads {
    /// Starts noting what is read below `root`, and reads the change's own effect
    /// on it: a file whose attributes the change alters, and whose checkout alters
    /// with them, is one of the files it changes, though its blob is not. A
    /// `pushed` run judges a commit and no edit, so every committed change is one.
    pub fn watch(
        root: &Path,
        changes: &mut GitChanges,
        pushed: bool,
    ) -> Result<Reads, DiscoveryError> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        keep_committed(&root, changes, pushed)?;
        let mut shown = BTreeMap::new();
        for (path, effect) in effects(&root, changes)? {
            if effect.changes_the_checkout {
                changes.changed.insert(path.clone());
                if let Some(whole) = changes.unnarrowed.as_mut() {
                    whole.changed.insert(path.clone());
                }
            }
            if let Some(text) = effect.shown {
                shown.insert((changes.merge_base.clone(), path), text);
            }
        }
        watched().push(Watched {
            id,
            root: root.clone(),
            read: BTreeSet::new(),
            decisions: BTreeSet::new(),
            hashed: BTreeSet::new(),
            shown,
        });
        Ok(Reads {
            id,
            root,
            pushed,
            merge_base: changes.merge_base.clone(),
            configuration: BTreeSet::new(),
        })
    }

    pub fn pushed(&self) -> bool {
        self.pushed
    }

    /// Notes a name of the configuration file, which is read before the watch
    /// begins.
    pub fn configuration(&mut self, name: &Path) {
        self.configuration.insert(name.to_path_buf());
        note(&self.root.join(name), Use::Decision);
    }

    /// The files read whose content is not the committed content beyond line
    /// endings and that nobody edited; in a pushed run also every edit and each of
    /// `missing`, which the run took for deleted, and in any run one of those that
    /// git was told to leave out or not to look at. A file the commit does not hold is
    /// one in a pushed run when it is one of `records`, the configuration, or was
    /// read to decide a gate or a waiver. A file in a submodule is compared with the
    /// submodule's commit the tree names. A file under a `filter` driver and no other of the attributes, of
    /// which only the hash was taken, is left out: the hash is of what the driver
    /// gave when the pin was made, and a change of it shows as a stale pin.
    pub fn not_as_committed<'a>(
        &self,
        missing: impl IntoIterator<Item = &'a PathBuf>,
        records: impl IntoIterator<Item = &'a PathBuf>,
    ) -> Result<Vec<NotAsCommitted>, DiscoveryError> {
        let (read, hashed, mut decisive) = {
            let all = watched();
            let Some(w) = all.iter().find(|w| w.id == self.id) else {
                return Ok(Vec::new());
            };
            (w.read.clone(), w.hashed.clone(), w.decisions.clone())
        };
        decisive.extend(records.into_iter().cloned());
        let head = Held::new(entries_of(&self.root, "HEAD")?);
        let mut submodules = Submodules::default();
        let mut out: BTreeMap<PathBuf, String> = BTreeMap::new();
        let gone: Vec<&PathBuf> = missing
            .into_iter()
            .filter(|path| head.entries.contains_key(*path))
            .collect();
        if !gone.is_empty() {
            let unlisted = unlisted(&self.root)?;
            for path in gone {
                if let Some(why) = unlisted.get(path).or(self.pushed.then_some(&GONE)) {
                    out.insert(path.clone(), why.to_string());
                }
            }
        }
        let mut compared: BTreeSet<PathBuf> = BTreeSet::new();
        let mut content: BTreeSet<PathBuf> = BTreeSet::new();
        for (one, whole) in read
            .iter()
            .map(|r| (r, false))
            .chain(hashed.iter().map(|r| (r, true)))
        {
            match self.placed(one, &head, &decisive, &mut submodules) {
                Ok(paths) => {
                    if !whole {
                        content.extend(paths.iter().cloned());
                    }
                    compared.extend(paths);
                }
                Err((path, why)) => drop(out.entry(path).or_insert(why)),
            }
        }
        let differing = differing(&self.root, &head.entries, &compared)?;
        let unexplained = self.unexplained(&head.entries, differing, &content)?;
        for (path, why) in unexplained.into_iter().chain(submodules.differing()?) {
            let path = path.strip_prefix(&self.root).unwrap_or(&path).to_path_buf();
            out.entry(path).or_insert(why);
        }
        Ok(out
            .into_iter()
            .map(|(path, why)| NotAsCommitted { path, why })
            .collect())
    }

    /// The entries of `head` one read has to agree with, or why there is none.
    /// A file in a submodule is left to `submodules`.
    fn placed(
        &self,
        one: &Read,
        head: &Held,
        decisive: &BTreeSet<PathBuf>,
        submodules: &mut Submodules,
    ) -> Result<Vec<PathBuf>, (PathBuf, String)> {
        let named = one.named.clone();
        let mut out = Vec::new();
        // The name asked for, too: where names differ only by case, two entries
        // can be one file. And each link on the way to it.
        for part in named.iter().flat_map(|n| n.ancestors()) {
            let link = |(mode, _): &(String, String)| mode == LINK;
            let whole = Some(part) == named.as_deref();
            if head
                .entries
                .get(part)
                .is_some_and(|e| whole && !is_submodule(e) || link(e))
            {
                out.push(part.to_path_buf());
            }
        }
        let configured = named
            .as_ref()
            .is_some_and(|n| self.configuration.contains(n));
        let decided = named.as_ref().is_some_and(|n| decisive.contains(n));
        let said = |why: &str| {
            let shown = named.clone().or(match &one.real {
                Real::At(p) => Some(p.clone()),
                _ => None,
            });
            Err((shown.unwrap_or_default(), why.to_string()))
        };
        let at = match &one.real {
            // Nothing was read: a link to nothing, or no file, which is an edit where
            // the commit holds one.
            Real::Gone => {
                let gone = named.as_ref().is_some_and(|n| {
                    out.contains(n) && std::fs::symlink_metadata(self.root.join(n)).is_err()
                });
                return if gone && self.pushed {
                    said(GONE)
                } else {
                    Ok(Vec::new())
                };
            }
            Real::Outside if configured => return Ok(out),
            Real::Outside if out.is_empty() && !decided => return Ok(out),
            Real::Outside => {
                return said("it leads out of the repository, so the commit does not hold it")
            }
            Real::At(at) => at,
        };
        let in_git = |p: &PathBuf| {
            p.components()
                .next()
                .is_some_and(|c| c.as_os_str() == ".git")
        };
        if in_git(at) || self.root.join(at).is_dir() {
            return Ok(Vec::new());
        }
        if head.entries.contains_key(at) {
            out.push(at.clone());
            return Ok(out);
        }
        if head.submodule_above(at).is_some() {
            return match (configured, submodules.place(&self.root, head, at)) {
                (false, Err(why)) => said(&why),
                (false, Ok(false)) if self.pushed && decided => said(NOT_HELD),
                _ => Ok(out),
            };
        }
        if head.under_another_case(&self.root, at) {
            return said(CASE);
        }
        if self.pushed && decided {
            return said(NOT_HELD);
        }
        Ok(out)
    }

    /// Those of `differing` that are not edits, with the reason. In a pushed run
    /// an edit is one of them.
    fn unexplained(
        &self,
        head: &Entries,
        mut differing: BTreeMap<PathBuf, Differs>,
        content: &BTreeSet<PathBuf>,
    ) -> Result<Vec<(PathBuf, String)>, DiscoveryError> {
        if differing.is_empty() {
            return Ok(Vec::new());
        }
        let tree = Tree::at(&self.root, "HEAD", head)?;
        let paths: Vec<PathBuf> = differing.keys().cloned().collect();
        let attributes = tree.attributes(&paths)?;
        let doubtful = tree.doubtful_attributes()?;
        let doubt = |path: &Path| {
            doubtful
                .iter()
                .find(|a| a.parent().is_none_or(|dir| path.starts_with(dir)))
        };
        let set = |path: &Path| attributes.get(path).cloned().unwrap_or_default();
        differing.retain(|path, _| {
            let set = set(path);
            let only_filter = !set.is_empty() && set.iter().all(|a| a.starts_with("filter="));
            content.contains(path) || !only_filter || doubt(path).is_some()
        });
        let paths: Vec<PathBuf> = differing.keys().cloned().collect();
        let (edited, again, before) = if self.pushed || paths.is_empty() {
            Default::default()
        } else {
            let edited: HashSet<PathBuf> = crate::uncommitted_paths(&self.root)?;
            let base = entries_of(&self.root, &self.merge_base)?;
            let held: Vec<PathBuf> = paths
                .iter()
                .filter(|p| base.get(*p).is_some_and(is_file))
                .cloned()
                .collect();
            let mut before = Tree::at(&self.root, &self.merge_base, &base)?.checkout(&held)?;
            // The base's own content put back is an edit; only a conversion of it is not.
            let plain = blobs(&self.root, &base, &held)?;
            before.retain(|path, made| {
                plain
                    .get(path)
                    .is_none_or(|blob| !same_but_line_endings(made, blob))
            });
            (edited, tree.checkout(&paths)?, before)
        };
        let mut out = Vec::new();
        for (path, differs) in differing {
            let set = set(&path);
            let attributes = if set.is_empty() {
                String::new()
            } else {
                format!(", under the attribute {}", set.join(", "))
            };
            let why = match differs {
                Differs::Unread(why) => format!("it could not be compared ({why})"),
                Differs::Holds(_) if self.pushed => {
                    format!("it differs from the commit{attributes}")
                }
                Differs::Holds(on_disk) => {
                    let as_checked_out = |made: &HashMap<PathBuf, Vec<u8>>| {
                        made.get(&path)
                            .is_some_and(|m| same_but_line_endings(&on_disk, m))
                    };
                    if let Some(attributes) = doubt(&path) {
                        format!(
                            "it differs from the commit, and {} is a link or is converted itself, so whether it was edited is not known",
                            attributes.display()
                        )
                    } else if edited.contains(&path)
                        && !as_checked_out(&again)
                        && !as_checked_out(&before)
                    {
                        continue;
                    } else {
                        format!("its checkout differs from the commit{attributes}")
                    }
                }
            };
            out.push((path, why));
        }
        Ok(out)
    }
}

const GONE: &str = "the commit holds it and the checkout does not";
const LEFT_OUT: &str = "the commit holds it and the checkout does not, because git was told to leave it out (skip-worktree, as in a sparse checkout): run `git sparse-checkout disable`";
const ASSUMED: &str = "the commit holds it and the checkout does not, and git was told to take it as unchanged (assume-unchanged): run `git update-index --no-assume-unchanged` with its path";
const NOT_HELD: &str = "the commit does not hold it";
const CASE: &str = "the commit holds it under a name that differs by case";
const LINK: &str = "120000";

fn is_submodule((mode, _): &(String, String)) -> bool {
    mode == "160000"
}

/// A commit's entries, with the names they have when case is folded.
struct Held {
    entries: Entries,
    folded: std::cell::OnceCell<HashMap<String, Vec<PathBuf>>>,
}

impl Held {
    fn new(entries: Entries) -> Held {
        Held {
            entries,
            folded: Default::default(),
        }
    }

    fn submodule_above(&self, path: &Path) -> Option<(PathBuf, String)> {
        let held = path.ancestors().find_map(|a| self.entries.get_key_value(a));
        held.filter(|(_, entry)| is_submodule(entry))
            .map(|(at, (_, id))| (at.clone(), id.clone()))
    }

    /// Whether the file at `path`, which is no entry, is that of one.
    fn under_another_case(&self, root: &Path, path: &Path) -> bool {
        let folded = self.folded.get_or_init(|| {
            let mut out: HashMap<String, Vec<PathBuf>> = HashMap::new();
            for held in self.entries.keys() {
                let name = held.to_string_lossy().to_lowercase();
                out.entry(name).or_default().push(held.clone());
            }
            out
        });
        let real = |p: &Path| std::fs::canonicalize(root.join(p)).ok();
        folded
            .get(&path.to_string_lossy().to_lowercase())
            .is_some_and(|names| names.iter().any(|n| real(n) == real(path)))
    }
}

/// The files read in submodules, by the submodule's directory, and what the
/// commit named for each submodule holds. A submodule's own state is not this
/// repository's edit, so any difference refuses, whoever made it.
#[derive(Default)]
struct Submodules {
    known: HashMap<PathBuf, Result<Held, String>>,
    read: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

impl Submodules {
    /// Takes the file at `path` below `root`, which `held` has a submodule above,
    /// to be compared, or says why it cannot be. `false` when no commit holds it.
    fn place(&mut self, root: &Path, held: &Held, path: &Path) -> Result<bool, String> {
        let (mut within, mut path) = (root.to_path_buf(), path.to_path_buf());
        let mut above = held.submodule_above(&path);
        while let Some((at, id)) = above {
            within = within.join(&at);
            path = path.strip_prefix(&at).unwrap_or(&path).to_path_buf();
            let known = self
                .known
                .entry(within.clone())
                .or_insert_with(|| submodule_entries(&within, &id));
            let held = known.as_ref().map_err(String::clone)?;
            if held.entries.contains_key(&path) {
                self.read.entry(within).or_default().insert(path);
                return Ok(true);
            }
            above = held.submodule_above(&path);
            if above.is_none() && held.under_another_case(&within, &path) {
                return Err(CASE.to_string());
            }
        }
        Ok(false)
    }

    fn differing(&self) -> Result<Vec<(PathBuf, String)>, DiscoveryError> {
        let mut out = Vec::new();
        for (within, paths) in &self.read {
            let Some(Ok(held)) = self.known.get(within) else {
                continue;
            };
            for (path, differs) in differing(Repo::submodule(within), &held.entries, paths)? {
                let why = match differs {
                    Differs::Holds(_) => "it differs from the commit of its submodule".to_string(),
                    Differs::Unread(why) => format!("it could not be compared ({why})"),
                };
                out.push((within.join(path), why));
            }
        }
        Ok(out)
    }
}

/// What the commit `id` of the submodule checked out at `within` holds.
fn submodule_entries(within: &Path, id: &str) -> Result<Held, String> {
    // Without its own `.git` there, git would answer for the repository around it.
    if std::fs::symlink_metadata(within.join(".git")).is_err() {
        return Err("it is in a submodule that is not checked out".to_string());
    }
    let repo = Repo::submodule(within);
    let head = output(repo.git(), &["rev-parse", "--verify", "HEAD"], within)
        .map_err(|e| format!("its submodule could not be read: {e}"))?;
    if String::from_utf8_lossy(&head).trim() != id {
        return Err(format!(
            "its submodule is not at {id}, the commit named for it: run `git submodule update`, or commit the pointer"
        ));
    }
    entries_of(repo, id)
        .map(Held::new)
        .map_err(|e| format!("its submodule could not be read: {e}"))
}

/// The repository git is asked about.
#[derive(Clone, Copy)]
struct Repo<'a> {
    root: &'a Path,
    /// A submodule: what the environment says of the repository is not about it.
    submodule: bool,
}

impl<'a> From<&'a Path> for Repo<'a> {
    fn from(root: &'a Path) -> Repo<'a> {
        Repo {
            root,
            submodule: false,
        }
    }
}

impl<'a> From<&'a PathBuf> for Repo<'a> {
    fn from(root: &'a PathBuf) -> Repo<'a> {
        root.as_path().into()
    }
}

impl<'a> Repo<'a> {
    fn submodule(root: &'a Path) -> Repo<'a> {
        Repo {
            root,
            submodule: true,
        }
    }

    fn git(self) -> GitRun {
        let run = GitRun::judged().cwd(self.root);
        if self.submodule {
            run.without_repository_env()
        } else {
            run
        }
    }
}

/// Puts back each committed change the list of changes leaves out because the
/// checkout holds the base's content again: in a pushed run always, else where
/// that content is the commit's own checkout and nobody's edit.
fn keep_committed(
    root: &Path,
    changes: &mut GitChanges,
    pushed: bool,
) -> Result<(), DiscoveryError> {
    let mut dropped = committed_changes(root, &changes.merge_base, "HEAD")?;
    dropped.retain(|c| !changes.unnarrowed().changed.contains(&c.path));
    if dropped.is_empty() {
        return Ok(());
    }
    if !pushed {
        let head = entries_of(root, "HEAD")?;
        let paths: Vec<PathBuf> = dropped
            .iter()
            .map(|c| c.path.clone())
            .filter(|p| head.get(p).is_some_and(is_file))
            .collect();
        let made = Tree::at(root, "HEAD", &head)?.checkout(&paths)?;
        dropped.retain(|c| {
            let on_disk = std::fs::read(root.join(&c.path)).ok();
            on_disk.is_some() && on_disk.as_ref() == made.get(&c.path)
        });
    }
    let sets = std::iter::once(&mut changes.unnarrowed)
        .flatten()
        .map(|whole| (&mut whole.changed, &mut whole.added, &mut whole.deleted))
        .chain(std::iter::once((
            &mut changes.changed,
            &mut changes.added,
            &mut changes.deleted,
        )));
    for (changed, added, deleted) in sets {
        for change in &dropped {
            changed.insert(change.path.clone());
            match change.status {
                'A' => drop(added.insert(change.path.clone())),
                'D' => drop(deleted.insert(change.path.clone())),
                _ => {}
            }
        }
    }
    Ok(())
}

/// The paths whose absence git was told not to list, and what told it: the index
/// marks each skip-worktree (`S`) or assume-unchanged (a small letter).
fn unlisted(root: &Path) -> Result<HashMap<PathBuf, &'static str>, DiscoveryError> {
    let listed = output(Repo::from(root).git(), &["ls-files", "-v", "-z"], root)?;
    Ok(listed
        .split(|b| *b == 0)
        .filter_map(|entry| {
            let why = match entry.first()? {
                b'S' | b's' => LEFT_OUT,
                tag if tag.is_ascii_lowercase() => ASSUMED,
                _ => return None,
            };
            Some((path_of(entry.get(2..)?), why))
        })
        .collect())
}

fn is_file((mode, _): &(String, String)) -> bool {
    mode.starts_with("100")
}

/// `\r\n` counts as `\n`; a `\r` alone is content.
fn same_but_line_endings(a: &[u8], b: &[u8]) -> bool {
    fn plain(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(bytes.len());
        for (i, b) in bytes.iter().enumerate() {
            if *b != b'\r' || bytes.get(i + 1) != Some(&b'\n') {
                out.push(*b);
            }
        }
        out
    }
    a == b || plain(a) == plain(b)
}

#[cfg(unix)]
fn path_of(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
}

#[cfg(not(unix))]
fn path_of(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(unix)]
fn bytes_of(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn bytes_of(path: &Path) -> Vec<u8> {
    path.to_string_lossy().replace('\\', "/").into_bytes()
}

/// Each path followed by a NUL, as git's `-z --stdin` readers take them.
fn listed(paths: &[PathBuf]) -> Vec<u8> {
    let mut out = Vec::new();
    for path in paths {
        out.extend(bytes_of(path));
        out.push(0);
    }
    out
}

fn entries_of<'a>(repo: impl Into<Repo<'a>>, commit: &str) -> Result<Entries, DiscoveryError> {
    let repo = repo.into();
    let args = ["ls-tree", "-r", "-z", "--full-tree", commit];
    let listed = output(repo.git(), &args, repo.root)?;
    let mut out = Entries::new();
    for entry in listed.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let Some(tab) = entry.iter().position(|b| *b == b'\t') else {
            continue;
        };
        let meta = String::from_utf8_lossy(&entry[..tab]).into_owned();
        let mut words = meta.split(' ');
        if let (Some(mode), Some(_), Some(id)) = (words.next(), words.next(), words.next()) {
            out.insert(
                path_of(&entry[tab + 1..]),
                (mode.to_string(), id.to_string()),
            );
        }
    }
    Ok(out)
}

/// A commit as a checkout of it alone is made: an index that holds its tree, over
/// an empty working directory, so git takes the attributes from the commit's own
/// `.gitattributes` entries, whatever kind they are, as it does for a checkout.
struct Tree<'a> {
    root: &'a Path,
    entries: &'a Entries,
    git_dir: String,
    scratch: Scratch,
}

/// A directory only this user can read, removed when it is dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Scratch {
    /// One that exists is somebody else's, so its name is not used.
    fn new() -> std::io::Result<Scratch> {
        use std::hash::{BuildHasher, Hasher};
        let mut failed = None;
        for _ in 0..8 {
            let random = std::collections::hash_map::RandomState::new()
                .build_hasher()
                .finish();
            let name = format!("urzua-tree-{}-{random:016x}", std::process::id());
            let at = std::env::temp_dir().join(name);
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            match builder.create(&at) {
                Ok(()) => return Ok(Scratch(at)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => failed = Some(e),
                Err(e) => return Err(e),
            }
        }
        Err(failed.unwrap_or_else(|| std::io::ErrorKind::AlreadyExists.into()))
    }
}

impl<'a> Tree<'a> {
    fn at(root: &'a Path, commit: &str, entries: &'a Entries) -> Result<Tree<'a>, DiscoveryError> {
        let git_dir = crate::run_git(root, &["rev-parse", "--absolute-git-dir"])?
            .trim_end_matches('\n')
            .to_string();
        let io = |source: std::io::Error| DiscoveryError::Spawn {
            args: "read-tree".to_string(),
            dir: root.to_path_buf(),
            source,
        };
        let scratch = Scratch::new().map_err(io)?;
        std::fs::create_dir(scratch.0.join("tree")).map_err(io)?;
        let tree = Tree {
            root,
            entries,
            git_dir,
            scratch,
        };
        output(tree.git(), &["read-tree", commit], root)?;
        Ok(tree)
    }

    fn dir(&self) -> PathBuf {
        self.scratch.0.join("tree")
    }

    fn git(&self) -> GitRun {
        let index = self.scratch.0.join("index").display().to_string();
        GitRun::judged()
            .args(["-c", "core.splitIndex=false", "-c", "index.sparse=false"])
            .cwd(&self.dir())
            .env("GIT_DIR", &self.git_dir)
            .env("GIT_WORK_TREE", &self.dir().display().to_string())
            .env("GIT_INDEX_FILE", &index)
    }

    fn attributes(&self, paths: &[PathBuf]) -> Result<Attributes, DiscoveryError> {
        let mut out = Attributes::new();
        if paths.is_empty() {
            return Ok(out);
        }
        let mut args = vec!["check-attr", "--cached", "-z", "--stdin"];
        args.extend(ATTRIBUTES);
        let said = output(self.git().stdin(&listed(paths)), &args, self.root)?;
        let mut fields = said.split(|b| *b == 0);
        while let (Some(path), Some(name), Some(value)) =
            (fields.next(), fields.next(), fields.next())
        {
            let name = String::from_utf8_lossy(name);
            let set = match String::from_utf8_lossy(value).as_ref() {
                "unspecified" | "unset" => continue,
                "set" => name.to_string(),
                value => format!("{name}={value}"),
            };
            out.entry(path_of(path)).or_default().push(set);
        }
        Ok(out)
    }

    /// What a checkout writes for each of `paths` that is a file of the commit.
    /// One git could not write is not among them.
    fn checkout(&self, paths: &[PathBuf]) -> Result<HashMap<PathBuf, Vec<u8>>, DiscoveryError> {
        let paths: Vec<PathBuf> = paths
            .iter()
            .filter(|p| self.entries.get(*p).is_some_and(is_file))
            .cloned()
            .collect();
        let mut out = HashMap::new();
        for some in paths.chunks(1000) {
            let run = self.git().stdin(&listed(some));
            // It exits 1 when a driver or an encoding fails, and the rest is made.
            let made = collected(
                run,
                &["checkout-index", "--temp", "-z", "--stdin"],
                self.root,
            )?;
            for record in made.stdout.split(|b| *b == 0) {
                let Some(tab) = record.iter().position(|b| *b == b'\t') else {
                    continue;
                };
                let at = self.dir().join(path_of(&record[..tab]));
                if let Ok(bytes) = std::fs::read(&at) {
                    out.insert(path_of(&record[tab + 1..]), bytes);
                }
                let _ = std::fs::remove_file(&at);
            }
        }
        Ok(out)
    }

    /// The `.gitattributes` entries that are links or spelled in another case, or whose own checkout is not
    /// their blob: what git reads from the commit and what it reads from the
    /// working tree are then two things.
    fn doubtful_attributes(&self) -> Result<Vec<PathBuf>, DiscoveryError> {
        let (files, mut out): (Vec<PathBuf>, Vec<PathBuf>) = self
            .entries
            .keys()
            .filter(|p| is_attributes(p))
            .cloned()
            .partition(|p| {
                p.ends_with(".gitattributes") && self.entries.get(p).is_some_and(is_file)
            });
        let set = self.attributes(&files)?;
        let files: Vec<PathBuf> = files.into_iter().filter(|p| set.contains_key(p)).collect();
        let made = self.checkout(&files)?;
        let blobs = blobs(self.root, self.entries, &files)?;
        out.extend(
            files
                .into_iter()
                .filter(|p| match (made.get(p), blobs.get(p)) {
                    (Some(made), Some(blob)) => !same_but_line_endings(made, blob),
                    _ => true,
                }),
        );
        Ok(out)
    }
}

/// In any case, since a file system can take one spelling for the other.
fn is_attributes(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(".gitattributes"))
}

fn collected(
    run: GitRun,
    args: &[&str],
    dir: &Path,
) -> Result<std::process::Output, DiscoveryError> {
    run.args(args).output().map_err(|e| DiscoveryError::Spawn {
        args: args.join(" "),
        dir: dir.to_path_buf(),
        source: e.into_io(),
    })
}

fn output(run: GitRun, args: &[&str], dir: &Path) -> Result<Vec<u8>, DiscoveryError> {
    let out = collected(run, args, dir)?;
    if !out.status.success() {
        return Err(DiscoveryError::NonZeroExit {
            args: args.join(" "),
            dir: dir.to_path_buf(),
            status: out.status,
            stderr: crate::git::stderr_text(&out),
        });
    }
    Ok(out.stdout)
}

/// The committed content of each of `paths`, asked for by object id, so no name
/// is one git cannot be asked about.
fn blobs<'a>(
    repo: impl Into<Repo<'a>>,
    entries: &Entries,
    paths: &[PathBuf],
) -> Result<HashMap<PathBuf, Vec<u8>>, DiscoveryError> {
    let repo = repo.into();
    let root = repo.root;
    let asked: Vec<(&PathBuf, &String)> = paths
        .iter()
        .filter_map(|p| entries.get(p).map(|(_, id)| (p, id)))
        .collect();
    let mut out = HashMap::new();
    for some in asked.chunks(200) {
        let ids: String = some.iter().map(|(_, id)| format!("{id}\n")).collect();
        let args = ["cat-file", "--batch"];
        let run = repo.git().stdin(ids.as_bytes());
        let given = output(run, &args, root)?;
        let mut rest = given.as_slice();
        for (path, id) in some {
            let taken = (|| {
                let end = rest.iter().position(|b| *b == b'\n')?;
                let line = String::from_utf8_lossy(&rest[..end]).into_owned();
                let size: usize = line.strip_prefix(&format!("{id} blob "))?.parse().ok()?;
                let body = rest.get(end + 1..end + 1 + size)?;
                rest = rest.get(end + 2 + size..)?;
                Some(body.to_vec())
            })();
            let Some(body) = taken else {
                return Err(DiscoveryError::Spawn {
                    args: args.join(" "),
                    dir: root.to_path_buf(),
                    source: std::io::Error::other(format!(
                        "git did not give the committed content of {}",
                        path.display()
                    )),
                });
            };
            out.insert((*path).clone(), body);
        }
    }
    Ok(out)
}

enum Differs {
    Holds(Vec<u8>),
    Unread(String),
}

/// Those of `paths` whose content in the checkout is not the committed one beyond
/// line endings, or cannot be read.
fn differing<'a>(
    repo: impl Into<Repo<'a>>,
    head: &Entries,
    paths: &BTreeSet<PathBuf>,
) -> Result<BTreeMap<PathBuf, Differs>, DiscoveryError> {
    let repo = repo.into();
    let root = repo.root;
    let paths: Vec<PathBuf> = paths.iter().cloned().collect();
    let mut out = BTreeMap::new();
    for some in paths.chunks(200) {
        let committed = blobs(repo, head, some)?;
        for path in some {
            let at = root.join(path);
            let link = head.get(path).is_some_and(|(mode, _)| mode == LINK) && is_link(&at);
            let on_disk = if link {
                std::fs::read_link(&at).map(|to| bytes_of(&to))
            } else {
                std::fs::read(&at)
            };
            match (on_disk, committed.get(path)) {
                (Ok(on_disk), Some(blob)) if same_but_line_endings(&on_disk, blob) => {}
                (Ok(on_disk), _) => drop(out.insert(path.clone(), Differs::Holds(on_disk))),
                (Err(e), _) => drop(out.insert(path.clone(), Differs::Unread(e.to_string()))),
            }
        }
    }
    Ok(out)
}

fn is_link(at: &Path) -> bool {
    std::fs::symlink_metadata(at).is_ok_and(|m| m.file_type().is_symlink())
}

/// What attributes do to one file the base holds.
struct Effect {
    /// The base's checkout, where it was not the committed text: `None` within
    /// when it was no text, or a driver made it.
    shown: Option<Option<String>>,
    /// The blob is the same in the head and the checkout is not.
    changes_the_checkout: bool,
}

/// The effect of the base's attributes on every file the change touches, and, when
/// the change touches a `.gitattributes`, of both sides' on every file it does
/// not. A `filter` driver is never run for it.
fn effects(root: &Path, changes: &GitChanges) -> Result<Vec<(PathBuf, Effect)>, DiscoveryError> {
    let base = changes.merge_base.as_str();
    let held = entries_of(root, base)?;
    let changed: HashSet<PathBuf> = committed_changes(root, base, "HEAD")?
        .into_iter()
        .map(|c| c.path)
        .chain(changes.unnarrowed().changed.iter().cloned())
        .collect();
    let altered = changed.iter().any(|p| is_attributes(p));
    if !altered && !held.keys().any(|p| is_attributes(p)) {
        return Ok(Vec::new());
    }
    let asked: Vec<PathBuf> = held
        .iter()
        .filter(|(p, e)| is_file(e) && (altered || changed.contains(*p)))
        .map(|(p, _)| p.clone())
        .collect();
    let then = Tree::at(root, base, &held)?;
    let head = entries_of(root, "HEAD")?;
    let now = Tree::at(root, "HEAD", &head)?;
    let (before, after) = (then.attributes(&asked)?, now.attributes(&asked)?);
    let driven =
        |set: Option<&Vec<String>>| set.into_iter().flatten().any(|a| a.starts_with("filter"));
    let asked: Vec<PathBuf> = asked
        .into_iter()
        .filter(|path| {
            let (was, is) = (before.get(path), after.get(path));
            let touched = changed.contains(path);
            !(was.is_none() && (touched || is.is_none()) || (was == is && !touched))
        })
        .collect();
    let made = |tree: &Tree, set: &Attributes, touched: bool| {
        let wanted: Vec<PathBuf> = asked
            .iter()
            .filter(|p| set.contains_key(*p) && !driven(set.get(*p)))
            .filter(|p| touched || !changed.contains(*p))
            .cloned()
            .collect();
        tree.checkout(&wanted).map(|made| (wanted, made))
    };
    let ((of_then, made_then), (of_now, made_now)) =
        (made(&then, &before, true)?, made(&now, &after, false)?);
    let compared: Vec<PathBuf> = of_then
        .iter()
        .chain(&of_now)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .cloned()
        .collect();
    let blobs = blobs(root, &held, &compared)?;
    let text = |path: &PathBuf, wanted: &HashSet<&PathBuf>, made: &HashMap<PathBuf, Vec<u8>>| {
        if !wanted.contains(path) {
            return None;
        }
        as_text(made.get(path), blobs.get(path))
    };
    let (of_then, of_now) = (of_then.iter().collect(), of_now.iter().collect());
    let mut out = Vec::new();
    for path in &asked {
        let shown = if driven(before.get(path)) {
            Some(None)
        } else {
            text(path, &of_then, &made_then)
        };
        let changes_the_checkout = !changed.contains(path)
            && (shown.is_some()
                || driven(after.get(path))
                || text(path, &of_now, &made_now).is_some());
        if shown.is_some() || changes_the_checkout {
            out.push((
                path.clone(),
                Effect {
                    shown,
                    changes_the_checkout,
                },
            ));
        }
    }
    Ok(out)
}

/// `None` where the checkout is the blob, else its text, `None` within when it is
/// no text or git could not make it.
fn as_text(checkout: Option<&Vec<u8>>, blob: Option<&Vec<u8>>) -> Option<Option<String>> {
    match (checkout, blob) {
        (Some(made), Some(blob)) if same_but_line_endings(made, blob) => None,
        (Some(made), _) => Some(String::from_utf8(made.clone()).ok()),
        (None, _) => Some(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carriage_return_alone_is_not_a_line_ending() {
        assert!(same_but_line_endings(b"a\r\nb\n", b"a\nb\r\n"));
        for other in [&b"a\rb\n"[..], b"a\r\r\nb\n", b"ab\n", b"a\nb\r"] {
            assert!(!same_but_line_endings(b"a\nb\n", other), "{other:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_scratch_directory_is_its_users_alone_and_removed() {
        use std::os::unix::fs::PermissionsExt;
        let (one, other) = (Scratch::new().unwrap(), Scratch::new().unwrap());
        assert_ne!(one.0, other.0);
        let mode = std::fs::metadata(&one.0).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        let at = one.0.clone();
        drop(one);
        assert!(!at.exists());
    }

    #[test]
    fn the_remote_branch_is_suggested_and_then_the_branch() {
        let all = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let two = all(&["refs/tags/main", "refs/heads/main"]);
        assert_eq!(crate::remedy(&two), "refs/heads/main");
        let three = all(&["refs/tags/main", "refs/heads/main", "refs/remotes/main"]);
        assert_eq!(crate::remedy(&three), "refs/remotes/main");
    }

    /// What the commit holds only a pointer or a link to is compared or said. What
    /// it does not hold at all is said where it decides something.
    #[cfg(unix)]
    #[test]
    fn a_file_the_commit_does_not_hold_is_said_where_it_decides_something() {
        let scratch = Scratch::new().unwrap();
        let elsewhere = Scratch::new().unwrap();
        let dir = scratch.0.canonicalize().unwrap();
        let git = |args: &[&str]| {
            let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
            let args: Vec<&str> = who.iter().chain(args).copied().collect();
            output(GitRun::new().cwd(&dir), &args, &dir).unwrap()
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("a"), "a\n").unwrap();
        std::fs::write(elsewhere.0.join("b"), "b\n").unwrap();
        std::os::unix::fs::symlink(&elsewhere.0, dir.join("out")).unwrap();
        git(&["add", "-A"]);
        let entry = format!("160000,{},sub", "1".repeat(40));
        git(&["update-index", "--add", "--cacheinfo", &entry]);
        git(&["commit", "-q", "-m", "c"]);
        std::fs::create_dir(dir.join("sub")).unwrap();
        for name in ["sub/b", "generated", "record", "decisive"] {
            std::fs::write(dir.join(name), "b\n").unwrap();
        }
        let records = [PathBuf::from("record")];
        for pushed in [true, false] {
            let mut changes = crate::changed_paths_since(&dir, "HEAD").unwrap();
            let mut reads = Reads::watch(&dir, &mut changes, pushed).unwrap();
            for name in [
                "a",
                "out/b",
                "sub/b",
                "none",
                ".git/HEAD",
                "generated",
                "record",
            ] {
                let _ = crate::read_to_string(&dir.join(name));
            }
            let _ = crate::read_to_decide(&dir.join("decisive"));
            let found = reads.not_as_committed([], &records).unwrap();
            let said: Vec<&str> = found.iter().map(|f| f.path.to_str().unwrap()).collect();
            let want: &[&str] = if pushed {
                &["decisive", "out/b", "record", "sub/b"]
            } else {
                &["out/b", "sub/b"]
            };
            assert_eq!(said, want, "{found:?}");
            // Who vouches for a configuration there is decided elsewhere.
            reads.configuration(Path::new("out/b"));
            reads.configuration(Path::new("sub/b"));
            let found = reads.not_as_committed([], &records).unwrap();
            assert_eq!(found.len(), want.len() - 2, "{found:?}");
        }
    }
}
