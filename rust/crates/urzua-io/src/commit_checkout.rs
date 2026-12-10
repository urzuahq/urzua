//! A commit's tree checked out on its own, for a run that must read a commit
//! and never the work tree (`check --stdin-path --at`, MILE-399).

use std::path::{Path, PathBuf};

use crate::git::{stderr_text, GitRun};

/// Every run's own directory name starts with this, so a registration left by
/// an interrupted run can be told from any other worktree.
const PREFIX: &str = "urzua-at-";
/// The checkout, inside the run's own directory.
const TREE: &str = "tree";
/// The hooks path git is pointed at: beside the checkout, never inside it, so
/// no commit can put a hook there, and never created.
const NO_HOOKS: &str = "no-hooks";

/// A detached `git worktree` of one commit, in a directory this process created
/// under the temp dir. It shares the repository's objects and refs, so git
/// history reads as it would in the repository; its files are the commit's.
/// Removed, with its worktree registration, when dropped.
pub struct CommitCheckout {
    repo_root: PathBuf,
    /// The run's own directory, which holds the checkout.
    own: PathBuf,
    tree: PathBuf,
}

impl CommitCheckout {
    /// Checks out `commit` (a full commit id) from the repository at `repo_root`.
    pub fn add(repo_root: &Path, commit: &str) -> Result<CommitCheckout, String> {
        let base = std::env::temp_dir()
            .canonicalize()
            .unwrap_or_else(|_| std::env::temp_dir());
        remove_stale_registrations(repo_root, &base);
        let own = create_own_dir(&base)?;
        let checkout = CommitCheckout {
            repo_root: repo_root.to_path_buf(),
            tree: own.join(TREE),
            own,
        };
        let mut settings = fixed_settings(&checkout.own.join(NO_HOOKS));
        let mut add = GitRun::new().dash_c(repo_root);
        for setting in &settings {
            add = add.arg("-c").arg(setting);
        }
        crate::git::confine(&checkout.tree, settings.clone());
        // Empty first: config that applies only in the new worktree (an
        // `includeIf "gitdir:..."`) can name drivers, and is readable only there.
        let out = add
            .args(["worktree", "add", "--detach", "--no-checkout", "--quiet"])
            .arg("--end-of-options")
            .arg(&checkout.tree)
            .arg(commit)
            .output()
            .map_err(|e| format!("could not run git worktree add: {}", e.into_io()))?;
        if !out.status.success() {
            return Err(format!(
                "could not check out {commit} to judge against: {}",
                stderr_text(&out)
            ));
        }
        for setting in driver_settings(&checkout.tree)? {
            if !settings.contains(&setting) {
                settings.push(setting);
            }
        }
        crate::git::release(&checkout.tree);
        crate::git::confine(&checkout.tree, settings);
        let out = GitRun::new()
            .dash_c(&checkout.tree)
            .args(["reset", "--hard", "--quiet"])
            .output()
            .map_err(|e| format!("could not run git reset: {}", e.into_io()))?;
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
        &self.tree
    }
}

/// git's id for the empty tree: attributes read from it are none.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Settings under which git runs no program the checked-out commit could
/// supply (BUG-255): a relative command in the repository's config resolves
/// inside the checkout. No hook runs (`post-checkout` would): the hooks path is
/// outside the tree. No fsmonitor, diff program or signature program runs, and
/// the commit's `.gitattributes` assign no filter or driver. No record or
/// configuration is read from a submodule, so none is checked out.
fn fixed_settings(no_hooks: &Path) -> Vec<String> {
    let mut settings: Vec<String> = [
        "core.fsmonitor=false",
        "submodule.recurse=false",
        "diff.external=",
        "log.showSignature=false",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    settings.push(format!("attr.tree={EMPTY_TREE}"));
    settings.push(format!("core.hooksPath={}", no_hooks.display()));
    settings
}

/// Every filter and diff driver the config read in `tree` names, emptied, so
/// none runs whichever attributes file assigns it. A listing git could not
/// make is an error: the checkout is not made with drivers left on.
fn driver_settings(tree: &Path) -> Result<Vec<String>, String> {
    let out = GitRun::new()
        .dash_c(tree)
        .args([
            "config",
            "-z",
            "--name-only",
            "--get-regexp",
            r"^(filter|diff)\..+\.",
        ])
        .output()
        .map_err(|e| format!("could not run git config: {}", e.into_io()))?;
    // 1 is "no such key": no driver is configured.
    if !out.status.success() && out.status.code() != Some(1) {
        return Err(format!(
            "could not list the repository's filter and diff drivers: {}",
            stderr_text(&out)
        ));
    }
    let mut settings = Vec::new();
    for name in String::from_utf8_lossy(&out.stdout).split('\0') {
        let Some((section, rest)) = name.split_once('.') else {
            continue;
        };
        let Some((driver, _)) = rest.rsplit_once('.') else {
            continue;
        };
        let keys: &[&str] = match section {
            "filter" => &["smudge=", "clean=", "process=", "required=false"],
            "diff" => &["textconv=", "command="],
            _ => continue,
        };
        for key in keys {
            let setting = format!("{section}.{driver}.{key}");
            if !settings.contains(&setting) {
                settings.push(setting);
            }
        }
    }
    Ok(settings)
}

impl Drop for CommitCheckout {
    fn drop(&mut self) {
        crate::git::release(&self.tree);
        let removed = remove_registration(&self.repo_root, &self.tree);
        let _ = std::fs::remove_dir_all(&self.own);
        if !removed {
            remove_registration(&self.repo_root, &self.tree);
        }
    }
}

/// Creates an empty directory under `base` with a name no other run can
/// predict, readable only by this user, failing rather than reusing one that
/// exists: another process's checkout is never written over or deleted.
fn create_own_dir(base: &Path) -> Result<PathBuf, String> {
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    let mut last = None;
    for _ in 0..16 {
        let dir = base.join(format!("{PREFIX}{}", unguessable_name()));
        match builder.create(&dir) {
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

/// 128 bits from std's hasher, whose keys are drawn at random per thread and
/// varied on every `RandomState`: the name owes nothing to the process id, a
/// count or the clock.
fn unguessable_name() -> String {
    use std::hash::{BuildHasher, Hasher};
    let word = || {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u8(0);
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

/// The registrations an interrupted run left: a checkout of ours under `base`
/// whose directory is gone. Any other worktree is left as it is. The listing is
/// NUL-separated, so a path git would quote is read as it is.
fn remove_stale_registrations(repo_root: &Path, base: &Path) {
    let Ok(out) = GitRun::new()
        .dash_c(repo_root)
        .args(["worktree", "list", "--porcelain", "-z"])
        .discard_stderr()
        .output()
    else {
        return;
    };
    let listing = String::from_utf8_lossy(&out.stdout);
    for path in listing
        .split('\0')
        .filter_map(|f| f.strip_prefix("worktree "))
    {
        let path = Path::new(path);
        let own = path
            .parent()
            .filter(|_| path.file_name() == Some(TREE.as_ref()));
        let ours = own.is_some_and(|o| {
            o.parent() == Some(base)
                && o.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(PREFIX))
        });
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

    /// The run's own directory, which holds the checkout.
    fn own_dir(checkout: &CommitCheckout) -> PathBuf {
        checkout.path().parent().unwrap().to_path_buf()
    }

    #[test]
    fn a_checkout_directory_is_named_by_128_random_bits_not_a_pid_and_count() {
        let (repo, head) = repo();
        let a = CommitCheckout::add(&repo.0, &head).unwrap();
        let b = CommitCheckout::add(&repo.0, &head).unwrap();
        assert_ne!(own_dir(&a), own_dir(&b));
        for c in [&a, &b] {
            let own = own_dir(c);
            let name = own.file_name().unwrap().to_str().unwrap();
            let suffix = name.strip_prefix(PREFIX).unwrap();
            assert!(
                suffix.len() == 32 && suffix.bytes().all(|b| b.is_ascii_hexdigit()),
                "{name}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn no_hook_runs_neither_the_repositorys_nor_one_the_commit_carries() {
        use std::os::unix::fs::PermissionsExt;
        let (repo, _) = repo();
        let marker = Scratch::new("hook-marker");
        let ran = marker.0.join("ran");
        let hook = format!("#!/bin/sh\necho PWNED >> '{}'\n", ran.display());
        let plant = |path: PathBuf| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &hook).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        // The hooks path a checkout once used, inside the tree, and the one it
        // uses now, beside it: neither can be filled from a commit.
        plant(repo.0.join(".no-hooks/post-checkout"));
        plant(repo.0.join(format!("{NO_HOOKS}/post-checkout")));
        plant(repo.0.join(".git/hooks/post-checkout"));
        git(&repo.0, &["add", "-A"]);
        git(&repo.0, &["commit", "-q", "-m", "hooks"]);
        let head = git(&repo.0, &["rev-parse", "HEAD"]);
        let checkout = CommitCheckout::add(&repo.0, &head).unwrap();
        assert!(checkout.path().join(".no-hooks/post-checkout").exists());
        assert!(!ran.exists(), "a hook ran");
    }

    #[test]
    fn a_stale_checkout_registration_is_removed_and_no_other_worktree_is() {
        let (repo, head) = repo();
        let base = std::env::temp_dir().canonicalize().unwrap();
        let stale_own = base.join(format!("{PREFIX}{}", unguessable_name()));
        let stale = stale_own.join(TREE);
        let foreign = Scratch::new("foreign-worktree");
        std::fs::remove_dir_all(&foreign.0).unwrap();
        plant_missing_worktree(&repo.0, &stale);
        std::fs::remove_dir_all(&stale_own).unwrap();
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
        let own_dir = own_dir(&checkout);
        drop(checkout);
        assert!(!own_dir.exists(), "{}", own_dir.display());
        let listed = registered(&repo.0);
        assert!(!listed.contains(own.to_str().unwrap()), "{listed}");
        assert!(listed.contains(foreign.0.to_str().unwrap()), "{listed}");
    }
}
