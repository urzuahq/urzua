//! Whether a path is in a git directory, wherever that is: the `.git` of the
//! checkout, a separate git directory, a submodule's, a bare repository's. Its
//! hooks, its config and the files that say where they are live there. The
//! harness's hooks and the commands that write a file ask the same question.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::harness::gate::fold_path;

/// Whether a repository-relative `rel` names `.git` anywhere, in any letter
/// case: the git directory, or the pointer file of a submodule or worktree.
pub(crate) fn names_git(rel: &Path) -> bool {
    let named = |c: std::path::Component| fold_path(&c.as_os_str().to_string_lossy()) == ".git";
    rel.components().any(named)
}

/// The git directory, or the common directory, that holds `path` among those of
/// the repository `path` is in. It need not exist.
pub(crate) fn holding(path: &Path) -> Option<PathBuf> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    // The nearest directory that exists, and the rest of the path below it.
    let mut dir = abs.parent()?.to_path_buf();
    while !dir.is_dir() {
        dir = dir.parent()?.to_path_buf();
    }
    let rest = abs.strip_prefix(&dir).ok()?.to_path_buf();
    let dir = dir.canonicalize().ok()?;
    let real = dir.join(rest);
    git_dirs(&dir).into_iter().find(|p| real.starts_with(p))
}

/// The git directory and the common directory git finds from `dir`, asked once
/// per directory: a command may write a thousand records of one folder.
fn git_dirs(dir: &Path) -> Vec<PathBuf> {
    static ASKED: Mutex<Option<HashMap<PathBuf, Vec<PathBuf>>>> = Mutex::new(None);
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    asked
        .get_or_insert_with(HashMap::new)
        .entry(dir.to_path_buf())
        .or_insert_with(|| ask(dir).unwrap_or_default())
        .clone()
}

fn ask(dir: &Path) -> Option<Vec<PathBuf>> {
    let out = urzua_io::git::GitRun::new()
        .dash_c(dir)
        .args(["rev-parse", "--absolute-git-dir", "--git-common-dir"])
        .discard_stderr()
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let text = String::from_utf8(out.stdout).ok()?;
    let found = text.lines().filter_map(|l| dir.join(l).canonicalize().ok());
    Some(found.collect())
}
