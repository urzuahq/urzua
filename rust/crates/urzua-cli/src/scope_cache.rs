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

/// Below the git common directory.
const FILE: &str = "urzua/scope-index.json";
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
        Ok(dir) => dir.join(FILE),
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
            Ok(()) => None,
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

/// `git rev-parse --git-common-dir` of `repo_root`, absolute.
fn git_common_dir(repo_root: &Path) -> Result<PathBuf, String> {
    let out = urzua_io::git::GitRun::new()
        .dash_c(repo_root)
        .args(["rev-parse", "--git-common-dir"])
        .output()
        .map_err(|e| format!("could not run git: {}", e.into_io()))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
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

    /// Writers replace a large index over and over while a reader keeps
    /// parsing it: every read is a whole file, one writer's or another's.
    #[test]
    fn a_reader_racing_writers_only_ever_sees_a_whole_index() {
        let scratch = Scratch(
            std::env::temp_dir().join(format!("urzua-scope-cache-torn-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&scratch.0);
        let path = scratch.0.join("urzua/scope-index.json");
        let texts: Vec<String> = (0..4)
            .map(|w| {
                let stored = Stored {
                    engine: format!("writer {w}"),
                    entries: (0..40_000)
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
        let done = std::sync::atomic::AtomicBool::new(false);
        let (reads, torn) = std::thread::scope(|s| {
            let reader = s.spawn(|| {
                let (mut reads, mut torn) = (0usize, 0usize);
                while !done.load(std::sync::atomic::Ordering::Relaxed) {
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    reads += 1;
                    if serde_json::from_str::<Stored>(&text).is_err() {
                        torn += 1;
                    }
                }
                (reads, torn)
            });
            let writers: Vec<_> = texts
                .iter()
                .map(|t| s.spawn(|| (0..15).for_each(|_| write_replacing(&path, t).unwrap())))
                .collect();
            for w in writers {
                w.join().unwrap();
            }
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            reader.join().unwrap()
        });
        assert!(reads > 0, "the reader ran");
        assert_eq!(torn, 0, "{torn} of {reads} reads saw a partial index");
    }
}
