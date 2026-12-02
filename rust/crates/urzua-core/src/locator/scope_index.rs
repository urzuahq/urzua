//! The scope index a run can carry between processes (`MILE-398`): every
//! symbol scope resolved, keyed on the SHA-256 of the file text it was
//! resolved in, the resolver and the scope, so an entry answers only for the
//! exact text it was computed from. The caller hashes the text it read before
//! asking, which is why a changed file, record or configuration is a miss and
//! never a stale answer. Core touches no filesystem: the CLI installs the
//! entries it read and takes back what the run added.
//!
//! The state is per thread: a run is single-threaded, and two runs in one test
//! process must not share an index.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use super::{LocatorResolver, Scope, ScopeError, Span};

/// One index entry: a symbol scope's resolution.
pub type Resolution = Result<Span, ScopeError>;

/// A key: the text's digest, the resolver and the scope, hashed together.
pub type Key = [u8; 32];

/// What a run read from the index and what it added.
#[derive(Debug, Default)]
pub struct Index {
    pub entries: HashMap<Key, Resolution>,
    pub added: HashSet<Key>,
    pub used: HashSet<Key>,
}

thread_local! {
    static INDEX: RefCell<Option<Index>> = const { RefCell::new(None) };
}

/// The key of `(text digest, resolver, scope)`. The resolver and scope are
/// keyed in full by their `Debug` form, which `implementation_id` fixes; `None` (no resolver covers the file) is a value of its own.
pub fn key(digest: &[u8; 32], resolver: Option<&LocatorResolver>, scope: &Scope) -> Key {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"urzua scope index 1\0");
    h.update(digest);
    h.update(format!("\0{resolver:?}\0{scope:?}").as_bytes());
    h.finalize().into()
}

/// What resolves a scope in this build: the source of the resolver and of
/// this index's key, and every dependency's exact version (`Cargo.lock`, which
/// pins the regular-expression engine). An index written by a build that
/// differs in any of them is not read. A content identity, not a timestamp: two
/// builds of the same source share an index, and any change to that source
/// starts a fresh one.
pub fn implementation_id() -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for part in [
        env!("CARGO_PKG_VERSION").as_bytes(),
        include_bytes!("../locator.rs"),
        include_bytes!("scope_index.rs"),
        include_bytes!("../../../../Cargo.lock"),
    ] {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Starts carrying `entries` for this thread's runs until `take`.
pub fn install(entries: HashMap<Key, Resolution>) {
    INDEX.with(|i| {
        *i.borrow_mut() = Some(Index {
            entries,
            ..Index::default()
        })
    });
}

/// Stops carrying the index and returns it, with what the run added and used;
/// `None` when none was installed.
pub fn take() -> Option<Index> {
    INDEX.with(|i| i.borrow_mut().take())
}

/// The index's answer for the scope when it holds one, else `compute`'s,
/// recorded as added. Without an installed index, `compute` alone.
pub(super) fn through(
    digest: &[u8; 32],
    resolver: Option<&LocatorResolver>,
    scope: &Scope,
    compute: impl FnOnce() -> Resolution,
) -> Resolution {
    let installed = INDEX.with(|i| i.borrow().is_some());
    if !installed {
        return compute();
    }
    let k = key(digest, resolver, scope);
    let hit = INDEX.with(|i| {
        let mut i = i.borrow_mut();
        let index = i.as_mut()?;
        index.used.insert(k);
        index.entries.get(&k).cloned()
    });
    if let Some(hit) = hit {
        return hit;
    }
    let result = compute();
    INDEX.with(|i| {
        if let Some(index) = i.borrow_mut().as_mut() {
            index.entries.insert(k, result.clone());
            index.added.insert(k);
        }
    });
    result
}
