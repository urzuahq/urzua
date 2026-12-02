//! The scope index of `urzua_core::locator::scope_index`, kept between runs in
//! the repository's git directory (`MILE-398`). An entry is keyed on the
//! SHA-256 of the file text a scope was resolved in, so every run hashes what
//! it reads before an entry can answer: a changed file, a changed resolver in
//! the configuration or a different commit is a miss, never a stale answer, and
//! the work tree needs no key of its own. The file lives under
//! `git rev-parse --git-common-dir`, which no commit can write, so a pull
//! request cannot plant an index for its own checkout; linked worktrees share
//! it. It is tied to the source of the resolver and the dependency versions
//! that wrote it, since another resolver implementation may resolve the same
//! input differently.
//!
//! A missing, unreadable or foreign file is a full resolution with a notice;
//! the file is replaced by rename, so a concurrent run reads the old file or
//! the new one, never a torn one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use urzua_core::locator::scope_index::{self, Key, Resolution};
use urzua_core::report::{Notice, NoticeSeverity};

/// Below the git common directory; each build identity has its own file.
const DIR: &str = "urzua";
const PREFIX: &str = "scope-index-";
/// How many builds' indexes a repository keeps: the installed `urzua` the hooks
/// run and a few branch builds switch without evicting each other.
const KEEP_BUILDS: usize = 4;
const SUBJECT: &str = "cache.scope-index";
/// Above this many entries, only the ones the run used are kept.
const MAX_ENTRIES: usize = 50_000;

#[derive(Serialize, Deserialize)]
struct Stored {
    engine: String,
    entries: HashMap<String, Resolution>,
}

/// The index for one run: installed by `open`, written back by `close`.
pub(crate) struct ScopeCache {
    path: PathBuf,
    engine: String,
}

/// Reads the index of the repository at `repo_root` and installs it for this
/// thread. Returns the cache to close and the notice a full resolution owes, if
/// any. `None` for the cache when it cannot be kept (no git directory).
pub(crate) fn open(repo_root: &Path) -> (Option<ScopeCache>, Option<Notice>) {
    let engine = scope_index::implementation_id();
    let path = match git_common_dir(repo_root) {
        Ok(dir) => dir.join(DIR).join(file_name(&engine)),
        Err(e) => {
            return (
                None,
                Some(notice(&format!(
                    "the repository's git directory could not be found ({e}), so no scope index was read or kept; every scope was resolved"
                ))),
            )
        }
    };
    let (entries, why) = match read(&path, &engine) {
        Ok(entries) => (entries, None),
        Err(why) => (HashMap::new(), Some(why)),
    };
    scope_index::install(entries);
    let cache = ScopeCache { path, engine };
    (
        Some(cache),
        why.map(|why| {
            notice(&format!(
                "{why}; every scope was resolved, and the index was rebuilt"
            ))
        }),
    )
}

impl ScopeCache {
    /// Takes the index back and, when the run added an entry, replaces the
    /// file. A failed write is a notice: the run's result does not depend on it.
    pub(crate) fn close(self) -> Option<Notice> {
        let index = scope_index::take()?;
        if index.added.is_empty() {
            // Marks the build as in use, so `prune` keeps an index that is
            // read but never rewritten. The time comes from urzua-io's one
            // wall-clock read.
            let epoch = std::time::UNIX_EPOCH;
            if let Some(now) = urzua_io::real_elapsed_since(epoch).map(|d| epoch + d) {
                let _ = std::fs::File::options()
                    .write(true)
                    .open(&self.path)
                    .and_then(|f| f.set_modified(now));
            }
            return None;
        }
        let keep = |k: &Key| index.entries.len() <= MAX_ENTRIES || index.used.contains(k);
        let stored = Stored {
            engine: self.engine,
            entries: index
                .entries
                .iter()
                .filter(|(k, _)| keep(k))
                .map(|(k, v)| (hex(k), v.clone()))
                .collect(),
        };
        let text = serde_json::to_string(&stored).ok()?;
        match write_replacing(&self.path, &text) {
            Ok(()) => {
                prune(&self.path);
                None
            }
            Err(e) => Some(Notice {
                severity: NoticeSeverity::Warning,
                subject: SUBJECT.to_string(),
                message: format!(
                    "the scope index {} could not be written ({e}); the next run resolves every scope again",
                    self.path.display()
                ),
                detail: None,
            }),
        }
    }
}

fn notice(message: &str) -> Notice {
    Notice {
        severity: NoticeSeverity::Info,
        subject: SUBJECT.to_string(),
        message: message.to_string(),
        detail: None,
    }
}

/// The entries of the file at `path`, or why none were used.
fn read(path: &Path, engine: &str) -> Result<HashMap<Key, Resolution>, String> {
    let shown = path.display();
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!("no scope index at {shown}"));
        }
        Err(e) => return Err(format!("the scope index {shown} could not be read ({e})")),
    };
    let stored: Stored = serde_json::from_str(&text)
        .map_err(|e| format!("the scope index {shown} is corrupt ({e})"))?;
    if stored.engine != engine {
        return Err(format!(
            "the scope index {shown} was written by another urzua build"
        ));
    }
    let mut entries = HashMap::with_capacity(stored.entries.len());
    for (k, v) in stored.entries {
        let key = unhex(&k).ok_or_else(|| {
            format!("the scope index {shown} is corrupt (a key is not 64 hex digits)")
        })?;
        entries.insert(key, v);
    }
    Ok(entries)
}

/// The index file of the build `engine`.
fn file_name(engine: &str) -> String {
    format!("{PREFIX}{}.json", &engine[..engine.len().min(16)])
}

/// Removes the indexes of all but the `KEEP_BUILDS` most recently used builds
/// (a warm run touches its file), `kept` always among them. Only regular files
/// count. A file that cannot be listed or removed is left: pruning only bounds
/// the directory's size.
fn prune(kept: &Path) {
    let Some(dir) = kept.parent() else { return };
    let Ok(listing) = std::fs::read_dir(dir) else {
        return;
    };
    let mut others: Vec<(std::time::SystemTime, PathBuf)> = listing
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with(PREFIX)
                && name.ends_with(".json")
                && e.file_type().is_ok_and(|t| t.is_file())
        })
        .map(|e| e.path())
        .filter(|p| p != kept)
        .map(|p| {
            let modified = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (modified, p)
        })
        .collect();
    others.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, stale) in others.into_iter().skip(KEEP_BUILDS - 1) {
        let _ = std::fs::remove_file(stale);
    }
}

/// `git rev-parse --git-common-dir` of `repo_root`, absolute, read with the
/// harness's pinned git settings: the environment cannot point it at another
/// repository's git directory.
fn git_common_dir(repo_root: &Path) -> Result<PathBuf, String> {
    let out = crate::harness::pinned_git(repo_root)
        .capture_stderr()
        .args(["rev-parse", "--git-common-dir"])
        .output()
        .map_err(|e| format!("could not run git: {}", e.into_io()))?;
    if !out.status.success() {
        let code = out
            .status
            .code()
            .map_or_else(|| "a signal".to_string(), |c| format!("exit code {c}"));
        return Err(format!(
            "git rev-parse --git-common-dir failed with {code}: {}",
            urzua_io::git::stderr_text(&out)
        ));
    }
    let dir = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    Ok(if dir.is_absolute() {
        dir
    } else {
        repo_root.join(dir)
    })
}

/// Writes `text` to a temporary file unique to this process and write, then
/// renames it over `path`.
fn write_replacing(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let temp = dir.join(format!(
        ".scope-index.{}.{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn hex(key: &Key) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Key> {
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut key = [0u8; 32];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Removes the fixture directory on every exit path, a panic included.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Writers keep replacing a large index until a reader has parsed it
    /// `READS` times while they ran: every read is a whole file, one writer's
    /// or another's.
    #[test]
    fn a_reader_racing_writers_only_ever_sees_a_whole_index() {
        use std::sync::atomic::{AtomicBool, Ordering};
        const READS: usize = 200;
        let scratch = Scratch(
            std::env::temp_dir().join(format!("urzua-scope-cache-torn-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&scratch.0);
        let path = scratch.0.join("urzua/scope-index-test.json");
        let texts: Vec<String> = (0..4)
            .map(|w| {
                let stored = Stored {
                    engine: format!("writer {w}"),
                    entries: (0..20_000)
                        .map(|i| {
                            (
                                format!("{i:064x}"),
                                Ok(urzua_core::locator::Span {
                                    start: i,
                                    end: i + w,
                                }),
                            )
                        })
                        .collect(),
                };
                serde_json::to_string(&stored).unwrap()
            })
            .collect();
        write_replacing(&path, &texts[0]).unwrap();
        let done = AtomicBool::new(false);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let torn = std::thread::scope(|s| {
            let writers: Vec<_> = texts
                .iter()
                .map(|t| {
                    s.spawn(|| {
                        while !done.load(Ordering::Relaxed) && std::time::Instant::now() < deadline
                        {
                            write_replacing(&path, t).unwrap();
                        }
                    })
                })
                .collect();
            let mut torn = 0usize;
            for _ in 0..READS {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                if serde_json::from_str::<Stored>(&text).is_err() {
                    torn += 1;
                }
            }
            let in_time = std::time::Instant::now() < deadline;
            done.store(true, Ordering::Relaxed);
            for w in writers {
                w.join().unwrap();
            }
            assert!(
                in_time,
                "the writers stopped before {READS} reads were made"
            );
            torn
        });
        assert_eq!(torn, 0, "{torn} of {READS} reads saw a partial index");
    }

    /// A repository keeps the indexes of the most recent builds, the one just
    /// written always among them.
    #[test]
    fn writing_an_index_keeps_only_the_most_recent_builds() {
        let scratch = Scratch(
            std::env::temp_dir().join(format!("urzua-scope-cache-prune-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&scratch.0);
        let dir = scratch.0.join("urzua");
        std::fs::create_dir_all(&dir).unwrap();
        let base = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        for n in 0..6u64 {
            let p = dir.join(format!("{PREFIX}old{n}.json"));
            std::fs::write(&p, "{}").unwrap();
            std::fs::File::options()
                .write(true)
                .open(&p)
                .unwrap()
                .set_modified(base + std::time::Duration::from_secs(n))
                .unwrap();
        }
        std::fs::write(dir.join("approvals"), "not an index").unwrap();
        let squatter = dir.join(format!("{PREFIX}zdir.json"));
        std::fs::create_dir(&squatter).unwrap();
        std::fs::File::open(&squatter)
            .unwrap()
            .set_modified(base + std::time::Duration::from_secs(60))
            .unwrap();
        let kept = dir.join(file_name("0123456789abcdef0123"));
        std::fs::write(&kept, "{}").unwrap();
        prune(&kept);
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "approvals",
                "scope-index-0123456789abcdef.json",
                "scope-index-old3.json",
                "scope-index-old4.json",
                "scope-index-old5.json",
                "scope-index-zdir.json",
            ]
        );
    }

    /// Outside a repository the reason names git's exit code and carries git's
    /// own message.
    #[test]
    fn a_git_failure_keeps_gits_message() {
        let scratch = Scratch(
            std::env::temp_dir().join(format!("urzua-scope-cache-nogit-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&scratch.0);
        std::fs::create_dir_all(&scratch.0).unwrap();
        let why = git_common_dir(&scratch.0).unwrap_err();
        assert!(
            why.starts_with("git rev-parse --git-common-dir failed with exit code 128: ")
                && why.contains("not a git repository"),
            "{why}"
        );
    }

    /// A warm run, which adds no entry and so writes nothing, still marks its
    /// build's index as recently used, so `prune` does not evict it.
    #[test]
    fn a_warm_run_marks_its_index_as_recently_used() {
        let scratch = Scratch(
            std::env::temp_dir().join(format!("urzua-scope-cache-touch-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&scratch.0);
        std::fs::create_dir_all(&scratch.0).unwrap();
        let path = scratch.0.join(file_name("0123456789abcdef0123"));
        std::fs::write(&path, "{}").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
        scope_index::install(HashMap::new());
        let cache = ScopeCache {
            path: path.clone(),
            engine: "0123456789abcdef0123".to_string(),
        };
        assert!(cache.close().is_none());
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert!(
            modified > old + std::time::Duration::from_secs(1800),
            "the warm run left the index's mtime at {modified:?}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
    }
}
