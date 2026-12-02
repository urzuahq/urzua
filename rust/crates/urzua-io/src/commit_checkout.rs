//! A commit's tree checked out on its own, for a run that must read a commit
//! and never the work tree (`check --stdin-path --at`, MILE-399).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::git::{stderr_text, GitRun};

/// A detached `git worktree` of one commit under the temp dir. It shares the
/// repository's objects and refs, so git history reads as it would in the
/// repository; its files are the commit's. Removed, with its worktree entry,
/// when dropped.
pub struct CommitCheckout {
    repo_root: PathBuf,
    dir: PathBuf,
}

impl CommitCheckout {
    /// Checks out `commit` (a full commit id) from the repository at `repo_root`.
    pub fn add(repo_root: &Path, commit: &str) -> Result<CommitCheckout, String> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir()
            .canonicalize()
            .unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!("urzua-at-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // A repository's post-checkout hook is not this run's to execute.
        let no_hooks = dir.join(".no-hooks");
        let out = GitRun::new()
            .dash_c(repo_root)
            .arg("-c")
            .arg(format!("core.hooksPath={}", no_hooks.display()))
            .args(["worktree", "add", "--detach", "--quiet", "--end-of-options"])
            .arg(&dir)
            .arg(commit)
            .output()
            .map_err(|e| format!("could not run git worktree add: {}", e.into_io()))?;
        let checkout = CommitCheckout {
            repo_root: repo_root.to_path_buf(),
            dir,
        };
        if out.status.success() {
            Ok(checkout)
        } else {
            Err(format!(
                "could not check out {commit} to judge against: {}",
                stderr_text(&out)
            ))
        }
    }

    /// The checkout's root directory.
    pub fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for CommitCheckout {
    fn drop(&mut self) {
        let removed = GitRun::new()
            .dash_c(&self.repo_root)
            .args(["worktree", "remove", "--force", "--force"])
            .arg(&self.dir)
            .discard_stderr()
            .output()
            .is_ok_and(|o| o.status.success());
        if !removed {
            let _ = std::fs::remove_dir_all(&self.dir);
            let _ = GitRun::new()
                .dash_c(&self.repo_root)
                .args(["worktree", "prune"])
                .discard_stderr()
                .output();
        }
    }
}
