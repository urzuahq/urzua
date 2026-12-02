//! A commit's tree checked out on its own, for a run that must read a commit
//! and never the work tree (`check --stdin-path --at`, MILE-399).

use std::path::{Path, PathBuf};

use crate::git::{stderr_text, GitRun};

/// Every checkout's directory name starts with this, so a registration left by
/// an interrupted run can be told from any other worktree.
const PREFIX: &str = "urzua-at-";

/// A detached `git worktree` of one commit in a directory this process created
/// under the temp dir. It shares the repository's objects and refs, so git
/// history reads as it would in the repository; its files are the commit's.
/// Removed, with its worktree registration, when dropped.
pub struct CommitCheckout {
    repo_root: PathBuf,
    dir: PathBuf,
}

impl CommitCheckout {
    /// Checks out `commit` (a full commit id) from the repository at `repo_root`.
    pub fn add(repo_root: &Path, commit: &str) -> Result<CommitCheckout, String> {
        let base = std::env::temp_dir()
            .canonicalize()
            .unwrap_or_else(|_| std::env::temp_dir());
        remove_stale_registrations(repo_root, &base);
        let checkout = CommitCheckout {
            repo_root: repo_root.to_path_buf(),
            dir: create_own_dir(&base)?,
        };
        // A repository's post-checkout hook is not this run's to execute, and
        // no record or configuration is read from a submodule.
        let no_hooks = checkout.dir.join(".no-hooks");
        let out = GitRun::new()
            .dash_c(repo_root)
            .arg("-c")
            .arg(format!("core.hooksPath={}", no_hooks.display()))
            .args(["-c", "submodule.recurse=false"])
            .args(["worktree", "add", "--detach", "--quiet", "--end-of-options"])
            .arg(&checkout.dir)
            .arg(commit)
            .output()
            .map_err(|e| format!("could not run git worktree add: {}", e.into_io()))?;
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
        if !remove_registration(&self.repo_root, &self.dir) {
            let _ = std::fs::remove_dir_all(&self.dir);
            remove_registration(&self.repo_root, &self.dir);
        }
    }
}

/// Creates an empty directory under `base` with a name no other run can
/// predict, failing rather than reusing one that exists: another process's
/// checkout is never written over or deleted. `git worktree add` accepts an
/// empty directory.
fn create_own_dir(base: &Path) -> Result<PathBuf, String> {
    let mut last = None;
    for _ in 0..16 {
        let dir = base.join(format!("{PREFIX}{}", unguessable_name()));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => {
                return Err(format!(
                    "could not create a directory under {} to check the commit out in: {e}",
                    base.display()
                ))
            }
        }
    }
    Err(format!(
        "could not create a directory under {} to check the commit out in: {}",
        base.display(),
        last.map_or_else(String::new, |e| e.to_string())
    ))
}

/// 128 bits from std's randomly keyed hasher, mixed with the time, process id
/// and a per-process count.
fn unguessable_name() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let word = || {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(nanos);
        h.write_u32(std::process::id());
        h.write_usize(n);
        h.finish()
    };
    format!("{:016x}{:016x}", word(), word())
}

/// Removes the worktree registered at `dir` (its directory too, when present).
/// git removes the registration of a directory that is already gone.
fn remove_registration(repo_root: &Path, dir: &Path) -> bool {
    GitRun::new()
        .dash_c(repo_root)
        .args(["worktree", "remove", "--force", "--force"])
        .arg(dir)
        .discard_stderr()
        .output()
        .is_ok_and(|o| o.status.success())
}

/// The registrations an interrupted run left: a checkout of ours directly under
/// `base` whose directory is gone. Any other worktree is left as it is.
fn remove_stale_registrations(repo_root: &Path, base: &Path) {
    let Ok(out) = GitRun::new()
        .dash_c(repo_root)
        .args(["worktree", "list", "--porcelain"])
        .discard_stderr()
        .output()
    else {
        return;
    };
    let listing = String::from_utf8_lossy(&out.stdout);
    for path in listing.lines().filter_map(|l| l.strip_prefix("worktree ")) {
        let path = Path::new(path);
        let ours = path.parent() == Some(base)
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(PREFIX));
        if ours && !path.exists() {
            remove_registration(repo_root, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git should run");
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    /// A directory under the temp dir, removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(label: &str) -> Scratch {
            let base = std::env::temp_dir().canonicalize().unwrap();
            let path = base.join(format!("urzua-{label}-{}", unguessable_name()));
            std::fs::create_dir_all(&path).unwrap();
            Scratch(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A repository with one commit; returns it and the commit id.
    fn repo() -> (Scratch, String) {
        let dir = Scratch::new("checkout-repo");
        git(&dir.0, &["init", "-q"]);
        git(&dir.0, &["config", "user.email", "t@example.com"]);
        git(&dir.0, &["config", "user.name", "t"]);
        std::fs::write(dir.0.join("a.md"), "a\n").unwrap();
        git(&dir.0, &["add", "-A"]);
        git(&dir.0, &["commit", "-q", "-m", "a"]);
        let head = git(&dir.0, &["rev-parse", "HEAD"]);
        (dir, head)
    }

    fn registered(repo: &Path) -> String {
        git(repo, &["worktree", "list", "--porcelain"])
    }

    /// A worktree registered at `path` whose directory is then deleted, as an
    /// interrupted run or a temp cleaner leaves it.
    fn plant_missing_worktree(repo: &Path, path: &Path) {
        git(
            repo,
            &["worktree", "add", "-q", "--detach", path.to_str().unwrap()],
        );
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn a_checkout_never_deletes_a_directory_another_run_made() {
        let (repo, head) = repo();
        let base = std::env::temp_dir().canonicalize().unwrap();
        // What another run in another PID namespace would have created under the
        // name a pid and a counter give.
        let decoys: Vec<Scratch> = (0..16)
            .map(|n| {
                let d = Scratch(base.join(format!("{PREFIX}{}-{n}", std::process::id())));
                std::fs::create_dir_all(&d.0).unwrap();
                std::fs::write(d.0.join("live.md"), "another run's file\n").unwrap();
                d
            })
            .collect();
        let checkout = CommitCheckout::add(&repo.0, &head).unwrap();
        assert!(checkout.path().join("a.md").exists());
        for d in &decoys {
            assert!(
                d.0.join("live.md").exists(),
                "{} was deleted",
                d.0.display()
            );
        }
    }

    #[test]
    fn two_checkouts_of_one_commit_get_their_own_directories() {
        let (repo, head) = repo();
        let a = CommitCheckout::add(&repo.0, &head).unwrap();
        let b = CommitCheckout::add(&repo.0, &head).unwrap();
        assert_ne!(a.path(), b.path());
        let name = a.path().file_name().unwrap().to_str().unwrap();
        assert_eq!(name.len(), PREFIX.len() + 32, "{name}");
    }

    #[test]
    fn a_stale_checkout_registration_is_removed_and_no_other_worktree_is() {
        let (repo, head) = repo();
        let base = std::env::temp_dir().canonicalize().unwrap();
        let stale = base.join(format!("{PREFIX}{}", unguessable_name()));
        let foreign = Scratch::new("foreign-worktree");
        std::fs::remove_dir_all(&foreign.0).unwrap();
        plant_missing_worktree(&repo.0, &stale);
        plant_missing_worktree(&repo.0, &foreign.0);
        let _checkout = CommitCheckout::add(&repo.0, &head).unwrap();
        let listed = registered(&repo.0);
        assert!(!listed.contains(stale.to_str().unwrap()), "{listed}");
        assert!(listed.contains(foreign.0.to_str().unwrap()), "{listed}");
    }

    #[test]
    fn a_checkout_git_will_not_remove_is_cleaned_up_without_touching_other_worktrees() {
        let (repo, head) = repo();
        let foreign = Scratch::new("foreign-worktree");
        std::fs::remove_dir_all(&foreign.0).unwrap();
        plant_missing_worktree(&repo.0, &foreign.0);
        let checkout = CommitCheckout::add(&repo.0, &head).unwrap();
        let own = checkout.path().to_path_buf();
        // `git worktree remove` refuses a directory whose `.git` file is gone.
        std::fs::remove_file(own.join(".git")).unwrap();
        drop(checkout);
        assert!(!own.exists(), "{}", own.display());
        let listed = registered(&repo.0);
        assert!(!listed.contains(own.to_str().unwrap()), "{listed}");
        assert!(listed.contains(foreign.0.to_str().unwrap()), "{listed}");
    }
}
