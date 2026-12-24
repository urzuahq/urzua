//! Whether what a run read from the working tree is what is committed (BUG-319).
//!
//! A git attribute can make the checkout of a file hold other content than its
//! blob (`working-tree-encoding`, `ident`, a `filter` driver), and git still calls
//! it unmodified. A judgement of what is committed must not rest on such a file.
//! Every file a judged run reads goes through this crate, so the reads are noted
//! as they happen and compared with the commit once at the end: no reader has to
//! know, and none can be missed.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::git::GitRun;
use crate::{committed_changes, entries_at_commit, DiscoveryError, GitChanges};

const ATTRIBUTES: [&str; 3] = ["working-tree-encoding", "ident", "filter"];

/// The attributes set on each file, as `name=value` or `name`.
type Attributes = BTreeMap<PathBuf, Vec<String>>;

struct Watched {
    id: u64,
    root: PathBuf,
    read: BTreeSet<PathBuf>,
    /// Read only for a hash of the whole file.
    hashed: BTreeSet<PathBuf>,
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
}

impl Drop for Reads {
    fn drop(&mut self) {
        watched().retain(|w| w.id != self.id);
    }
}

pub(crate) fn note(path: &Path, whole: bool) {
    let mut all = watched();
    if all.is_empty() {
        return;
    }
    let Ok(real) = path.canonicalize() else {
        return;
    };
    for w in all.iter_mut() {
        if let Ok(rel) = real.strip_prefix(&w.root) {
            let set = if whole { &mut w.hashed } else { &mut w.read };
            set.insert(rel.to_path_buf());
        }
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

/// A file whose checkout is not its committed content, and the attribute that
/// makes it so when there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    pub path: PathBuf,
    pub attributes: Vec<String>,
}

impl Reads {
    /// Starts noting what is read below `root`, and reads the change's own effect
    /// on it: a file whose attributes the change alters, and whose checkout alters
    /// with them, is one of the files it changes, though its blob is not.
    pub fn watch(root: &Path, changes: &mut GitChanges) -> Result<Reads, DiscoveryError> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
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
            hashed: BTreeSet::new(),
            shown,
        });
        Ok(Reads { id, root })
    }

    /// Notes a file read before the watch began.
    pub fn include(&self, path: &Path) {
        note(path, false);
    }

    /// The files read whose content is not the committed content beyond line
    /// endings, though nobody edited them. A file under a `filter` driver of which
    /// only the hash was taken is left out: the hash is of what the driver gave
    /// when the pin was made, and a change of it shows as a stale pin.
    pub fn not_as_committed(&self) -> Result<Vec<Converted>, DiscoveryError> {
        let (read, hashed) = {
            let all = watched();
            let Some(w) = all.iter().find(|w| w.id == self.id) else {
                return Ok(Vec::new());
            };
            (w.read.clone(), w.hashed.clone())
        };
        let all: Vec<&Path> = read.union(&hashed).map(PathBuf::as_path).collect();
        let differing = differing_from_head(&self.root, &all)?;
        if differing.is_empty() {
            return Ok(Vec::new());
        }
        let edited: HashSet<PathBuf> = crate::uncommitted_paths(&self.root)?;
        let attributes = attributes_of(&Source::Checkout(&self.root), &differing)?;
        let mut out = Vec::new();
        for path in differing {
            let set = attributes.get(&path).cloned().unwrap_or_default();
            let only_hashed = !read.contains(&path);
            if only_hashed && set.iter().any(|a| a.starts_with("filter")) {
                continue;
            }
            let on_disk = std::fs::read(self.root.join(&path)).unwrap_or_default();
            let blob = blob_of(&self.root, "HEAD", &path)?;
            if same_but_line_endings(&on_disk, &blob) {
                continue;
            }
            // An edit is content neither the commit nor its checkout holds; git's
            // word is not enough, since an attribute that does not round-trip
            // makes an untouched file look edited.
            let checked_out = converted(&Source::Checkout(&self.root), "HEAD", &path)?;
            if edited.contains(&path) && !same_but_line_endings(&on_disk, &checked_out) {
                continue;
            }
            out.push(Converted {
                path,
                attributes: set,
            });
        }
        Ok(out)
    }
}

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

/// Where git takes a file's attributes from.
enum Source<'a> {
    /// The checkout, as every git command does.
    Checkout(&'a Path),
    /// A directory holding only one commit's `.gitattributes` files, with the
    /// repository's own git directory.
    Commit { git_dir: String, files: Scratch },
}

/// A directory removed when it is dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Source<'_> {
    fn at_commit(root: &Path, commit: &str) -> Result<Source<'static>, DiscoveryError> {
        let git_dir = crate::run_git(root, &["rev-parse", "--absolute-git-dir"])?
            .trim_end_matches('\n')
            .to_string();
        let io = |source: std::io::Error| DiscoveryError::Spawn {
            args: "check-attr".to_string(),
            dir: root.to_path_buf(),
            source,
        };
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("urzua-attributes-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(io)?;
        let files = Scratch(dir);
        let listed = crate::run_git(root, &["ls-tree", "-r", "-z", commit])?;
        for entry in listed.split('\0') {
            let Some((meta, path)) = entry.split_once('\t') else {
                continue;
            };
            let named = Path::new(path)
                .file_name()
                .is_some_and(|n| n == ".gitattributes");
            if named && meta.starts_with("100") {
                let to = files.0.join(path);
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent).map_err(io)?;
                }
                std::fs::write(&to, blob_of(root, commit, Path::new(path))?).map_err(io)?;
            }
        }
        Ok(Source::Commit { git_dir, files })
    }

    fn git(&self) -> GitRun {
        match self {
            Source::Checkout(root) => GitRun::judged().cwd(root),
            Source::Commit { git_dir, files } => {
                let tree = files.0.display().to_string();
                let index = files.0.join("no-index").display().to_string();
                GitRun::judged()
                    .cwd(&files.0)
                    .env("GIT_DIR", git_dir)
                    .env("GIT_WORK_TREE", &tree)
                    .env("GIT_INDEX_FILE", &index)
            }
        }
    }
}

fn output(run: GitRun, args: &[&str], dir: &Path) -> Result<Vec<u8>, DiscoveryError> {
    let args_str = args.join(" ");
    let out = run.args(args).output().map_err(|e| DiscoveryError::Spawn {
        args: args_str.clone(),
        dir: dir.to_path_buf(),
        source: e.into_io(),
    })?;
    if !out.status.success() {
        return Err(DiscoveryError::NonZeroExit {
            args: args_str,
            dir: dir.to_path_buf(),
            status: out.status,
            stderr: crate::git::stderr_text(&out),
        });
    }
    Ok(out.stdout)
}

fn blob_of(root: &Path, commit: &str, path: &Path) -> Result<Vec<u8>, DiscoveryError> {
    let spec = format!("{commit}:{}", path.display());
    output(
        GitRun::judged().cwd(root),
        &["cat-file", "blob", &spec],
        root,
    )
}

/// `commit`'s blob at `path` as a checkout under `source`'s attributes writes it.
fn converted(source: &Source<'_>, commit: &str, path: &Path) -> Result<Vec<u8>, DiscoveryError> {
    let spec = format!("{commit}:{}", path.display());
    output(source.git(), &["cat-file", "--filters", &spec], path)
}

fn attributes_of(source: &Source<'_>, paths: &[PathBuf]) -> Result<Attributes, DiscoveryError> {
    let mut asked = Vec::new();
    for p in paths {
        asked.extend_from_slice(p.display().to_string().as_bytes());
        asked.push(0);
    }
    let mut args = vec!["check-attr", "-z", "--stdin"];
    args.extend(ATTRIBUTES);
    let listed = output(source.git().stdin(&asked), &args, Path::new("."))?;
    let listed = String::from_utf8_lossy(&listed).to_string();
    let mut fields = listed.split('\0');
    let mut out = Attributes::new();
    while let (Some(path), Some(name), Some(value)) = (fields.next(), fields.next(), fields.next())
    {
        let set = match value {
            "unspecified" | "unset" => continue,
            "set" => name.to_string(),
            value => format!("{name}={value}"),
        };
        out.entry(PathBuf::from(path)).or_default().push(set);
    }
    Ok(out)
}

/// Those of `paths` that `HEAD` holds as a file with other bytes than the
/// checkout's.
fn differing_from_head(root: &Path, paths: &[&Path]) -> Result<Vec<PathBuf>, DiscoveryError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut committed = BTreeMap::new();
    for some in paths.chunks(500) {
        committed.extend(entries_at_commit(root, "HEAD", some)?);
    }
    let files: Vec<(&PathBuf, &str)> = committed
        .iter()
        .filter(|(p, meta)| {
            meta.starts_with("100")
                && !p.display().to_string().contains('\n')
                && root.join(p).is_file()
        })
        .filter_map(|(p, meta)| Some((p, meta.rsplit(' ').next()?)))
        .collect();
    let mut asked = String::new();
    for (p, _) in &files {
        asked.push_str(&root.join(p).display().to_string());
        asked.push('\n');
    }
    let ids = output(
        GitRun::judged().cwd(root).stdin(asked.as_bytes()),
        &["hash-object", "--no-filters", "--stdin-paths"],
        root,
    )?;
    let ids = String::from_utf8_lossy(&ids).to_string();
    Ok(files
        .iter()
        .zip(ids.lines())
        .filter(|((_, want), have)| want != have)
        .map(|((p, _), _)| (*p).clone())
        .collect())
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
    let is_attributes = |p: &Path| p.file_name().is_some_and(|n| n == ".gitattributes");
    let listed = crate::run_git(root, &["ls-tree", "-r", "-z", base])?;
    let held: Vec<PathBuf> = listed
        .split('\0')
        .filter_map(|e| e.split_once('\t'))
        .filter(|(meta, _)| meta.starts_with("100"))
        .map(|(_, path)| PathBuf::from(path))
        .collect();
    let changed: HashSet<PathBuf> = committed_changes(root, base, "HEAD")?
        .into_iter()
        .map(|c| c.path)
        .chain(changes.unnarrowed().changed.iter().cloned())
        .collect();
    let altered = changed.iter().any(|p| is_attributes(p));
    if !altered && !held.iter().any(|p| is_attributes(p)) {
        return Ok(Vec::new());
    }
    let asked: Vec<PathBuf> = held
        .into_iter()
        .filter(|p| altered || changed.contains(p))
        .collect();
    let (then, now) = (Source::at_commit(root, base)?, Source::Checkout(root));
    let (before, after) = (attributes_of(&then, &asked)?, attributes_of(&now, &asked)?);
    let driven =
        |set: Option<&Vec<String>>| set.into_iter().flatten().any(|a| a.starts_with("filter"));
    let mut out = Vec::new();
    for path in asked {
        let (was, is) = (before.get(&path), after.get(&path));
        let touched = changed.contains(&path);
        if was.is_none() && (touched || is.is_none()) || (was == is && !touched) {
            continue;
        }
        let blob = blob_of(root, base, &path)?;
        let shown = if driven(was) {
            Some(None)
        } else {
            as_text(converted(&then, base, &path), &blob)
        };
        let changes_the_checkout = !touched
            && (shown.is_some()
                || driven(is)
                || as_text(converted(&now, "HEAD", &path), &blob).is_some());
        if shown.is_some() || changes_the_checkout {
            out.push((
                path,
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
fn as_text(checkout: Result<Vec<u8>, DiscoveryError>, blob: &[u8]) -> Option<Option<String>> {
    match checkout {
        Ok(bytes) if same_but_line_endings(&bytes, blob) => None,
        Ok(bytes) => Some(String::from_utf8(bytes).ok()),
        Err(_) => Some(None),
    }
}
