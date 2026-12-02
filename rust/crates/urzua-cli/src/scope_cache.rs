//! The scope index of `urzua_core::locator::scope_index`, kept between runs in
//! `.urzua/cache` (`MILE-398`). An entry is keyed on the SHA-256 of the file
//! text a scope was resolved in, so every run hashes what it reads before an
//! entry can answer: a changed file, a changed resolver in the configuration
//! or a different commit is a miss, never a stale answer, and the work tree
//! needs no key of its own. The file is tied to the build that wrote it, since
//! a different resolver implementation may resolve the same input differently.
//!
//! A missing, unreadable or foreign file is a full resolution with a notice;
//! the file is replaced by rename, so a concurrent run reads the old file or
//! the new one, never a torn one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use urzua_core::locator::scope_index::{self, Key, Resolution};
use urzua_core::report::{Notice, NoticeSeverity};

const FILE: &str = ".urzua/cache/scope-index.json";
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

/// Reads the index under `repo_root` and installs it for this thread. Returns
/// the cache to close and the notice a full resolution owes, if any. `None`
/// for the cache when it cannot be kept (no build identity, no `.urzua`).
pub(crate) fn open(repo_root: &Path) -> (Option<ScopeCache>, Option<Notice>) {
    let path = repo_root.join(FILE);
    let Some(engine) = engine_identity() else {
        return (
            None,
            Some(notice(
                "the running urzua could not identify its own build, so no scope index was read or kept; every scope was resolved",
            )),
        );
    };
    if !repo_root.join(".urzua").is_dir() {
        return (
            None,
            Some(notice(
                "the repository has no .urzua directory to keep a scope index in; every scope was resolved",
            )),
        );
    }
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

/// The running build: its version and the size and modification time of its
/// executable, so a rebuilt binary of the same version starts a fresh index.
fn engine_identity() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let meta = std::fs::metadata(exe).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(format!(
        "{} {} {}.{:09}",
        env!("CARGO_PKG_VERSION"),
        meta.len(),
        modified.as_secs(),
        modified.subsec_nanos()
    ))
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
