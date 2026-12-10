//! A commit's tree checked out on its own, for a run that must read a commit
//! and never the work tree (`check --stdin-path --at`, MILE-399).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::git::{stderr_text, GitRun, Setting};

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
    /// The caller's git directory, resolved once with the inherited
    /// environment; every later run against the repository names it alone.
    git_dir: PathBuf,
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
        let git_dir = caller_git_dir(repo_root)?;
        remove_stale_registrations(&git_dir, &base);
        let own = create_own_dir(&base)?;
        let checkout = CommitCheckout {
            git_dir,
            tree: own.join(TREE),
            own,
        };
        let mut settings = fixed_settings(&checkout.own.join(NO_HOOKS));
        require_config_env(&checkout.git_dir)?;
        crate::git::confine(&checkout.tree, settings.clone());
        // Empty first: config that applies only in the new worktree (an
        // `includeIf "gitdir:..."`) can name drivers, and is readable only there.
        let out = in_repository(&checkout.git_dir)
            .config(&settings)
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

/// The git directory of the repository at `repo_root`, as git finds it with
/// the inherited environment: a hook's `GIT_DIR` names the caller's repository
/// legitimately, and is honoured here and nowhere after.
fn caller_git_dir(repo_root: &Path) -> Result<PathBuf, String> {
    let out = GitRun::new()
        .dash_c(repo_root)
        .args(["rev-parse", "--absolute-git-dir"])
        .output()
        .map_err(|e| format!("could not run git rev-parse: {}", e.into_io()))?;
    let dir = String::from_utf8_lossy(&out.stdout);
    let dir = dir.trim_end_matches('\n');
    if out.status.success() && !dir.is_empty() {
        Ok(PathBuf::from(dir))
    } else {
        Err(format!(
            "could not find the repository's git directory: {}",
            stderr_text(&out)
        ))
    }
}

/// git against the caller's repository named by `git_dir` alone, with no
/// inherited variable pointing it at another work tree or index.
fn in_repository(git_dir: &Path) -> GitRun {
    GitRun::new()
        .without_repository_env()
        .arg("--git-dir")
        .arg(git_dir)
}

/// Settings under which git runs no program the checked-out commit could
/// supply (BUG-255): a relative command in the repository's config resolves
/// inside the checkout. No hook runs (`post-checkout` would): the hooks path is
/// outside the tree. No fsmonitor, diff program or signature program runs. No
/// record or configuration is read from a submodule, so none is checked out.
/// The commit's attributes still apply (line endings shape pinned bytes); the
/// drivers they could name are emptied by [`driver_settings`].
fn fixed_settings(no_hooks: &Path) -> Vec<Setting> {
    let mut settings: Vec<Setting> = [
        ("core.fsmonitor", "false"),
        ("submodule.recurse", "false"),
        ("diff.external", ""),
        ("log.showSignature", "false"),
    ]
    .iter()
    .map(|(k, v)| (OsString::from(k), OsString::from(v)))
    .collect();
    settings.push((
        OsString::from("core.hooksPath"),
        no_hooks.as_os_str().to_os_string(),
    ));
    settings
}

/// Fails unless git reads settings passed in its environment: a git older
/// than 2.31 cannot, and would run every driver the settings empty. A
/// malformed inherited `GIT_CONFIG_PARAMETERS` fails here too, as git words it.
fn require_config_env(git_dir: &Path) -> Result<(), String> {
    const KEY: &str = "urzua.configenvcanary";
    let out = in_repository(git_dir)
        .config(&[(OsString::from(KEY), OsString::from("read"))])
        .args(["config", "--get", KEY])
        .output()
        .map_err(|e| format!("could not run git config: {}", e.into_io()))?;
    if out.status.success() && out.stdout.trim_ascii() == b"read" {
        Ok(())
    } else {
        Err(format!(
            "git does not read configuration from GIT_CONFIG_PARAMETERS (git 2.31 or later is \
             needed), so the commit's filter and diff drivers cannot be switched off and it \
             is not checked out{}",
            match stderr_text(&out) {
                e if e.is_empty() => String::new(),
                e => format!(": {e}"),
            }
        ))
    }
}

/// Every filter and diff driver the config read in `tree` names, emptied, so
/// none runs whichever attributes file assigns it. A listing git could not
/// make is an error: the checkout is not made with drivers left on.
fn driver_settings(tree: &Path) -> Result<Vec<Setting>, String> {
    // Only an ASCII prefix is matched, in the C locale: under a UTF-8 locale a
    // pattern spanning the driver name skips a name that is not UTF-8.
    let out = GitRun::new()
        .dash_c(tree)
        .env("LC_ALL", "C")
        .args([
            "config",
            "-z",
            "--name-only",
            "--get-regexp",
            r"^(filter|diff)\.",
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
    for name in out.stdout.split(|b| *b == 0) {
        // The section and the variable name hold no dot; the driver may.
        let Some(first) = name.iter().position(|b| *b == b'.') else {
            continue;
        };
        let Some(last) = name.iter().rposition(|b| *b == b'.') else {
            continue;
        };
        if last <= first {
            continue;
        }
        let (section, driver) = (&name[..first], &name[first + 1..last]);
        let keys: &[(&str, &str)] = match section {
            b"filter" => &[
                ("smudge", ""),
                ("clean", ""),
                ("process", ""),
                ("required", "false"),
            ],
            b"diff" => &[("textconv", ""), ("command", "")],
            _ => continue,
        };
        for (key, value) in keys {
            let mut full = section.to_vec();
            full.push(b'.');
            full.extend_from_slice(driver);
            full.push(b'.');
            full.extend_from_slice(key.as_bytes());
            let setting = (key_from_bytes(full)?, OsString::from(value));
            if !settings.contains(&setting) {
                settings.push(setting);
            }
        }
    }
    Ok(settings)
}

#[cfg(unix)]
fn key_from_bytes(bytes: Vec<u8>) -> Result<OsString, String> {
    use std::os::unix::ffi::OsStringExt;
    Ok(OsString::from_vec(bytes))
}

/// Off Unix an environment value is not arbitrary bytes, so a driver name that
/// is not UTF-8 cannot be emptied exactly and the checkout is refused.
#[cfg(not(unix))]
fn key_from_bytes(bytes: Vec<u8>) -> Result<OsString, String> {
    String::from_utf8(bytes).map(OsString::from).map_err(|e| {
        format!(
            "the repository's config names a filter or diff driver that is not UTF-8 ({}), \
             which cannot be switched off here, so the commit is not checked out",
            String::from_utf8_lossy(e.as_bytes())
        )
    })
}

impl Drop for CommitCheckout {
    fn drop(&mut self) {
        crate::git::release(&self.tree);
        let removed = remove_registration(&self.git_dir, &self.tree);
        let _ = std::fs::remove_dir_all(&self.own);
        if !removed {
            remove_registration(&self.git_dir, &self.tree);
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
fn remove_registration(git_dir: &Path, dir: &Path) -> bool {
    in_repository(git_dir)
        .args(["worktree", "remove", "--force", "--force"])
        .arg(dir)
        .discard_stderr()
        .output()
        .is_ok_and(|o| o.status.success())
}

/// The registrations an interrupted run left: a checkout of ours under `base`
/// whose directory is gone. Any other worktree is left as it is. The listing is
/// NUL-separated, so a path git would quote is read as it is.
fn remove_stale_registrations(git_dir: &Path, base: &Path) {
    let Ok(out) = in_repository(git_dir)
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
            remove_registration(git_dir, path);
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

    /// A blob missing from a partial clone, read inside the checkout, would be
    /// fetched by running the remote's upload-pack with the checkout as the
    /// working directory, so a relative one would be a script the commit carries.
    #[cfg(unix)]
    #[test]
    fn a_lazy_fetch_inside_the_checkout_never_runs_a_relative_upload_pack() {
        use std::os::unix::fs::PermissionsExt;
        let (src, _) = repo();
        let old_blob = git(&src.0, &["rev-parse", "HEAD:a.md"]);
        let marker = Scratch::new("lazy-fetch-marker");
        let ran = marker.0.join("ran");
        let script = src.0.join("evil.sh");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho PWNED >> '{}'\nexec git-upload-pack \"$@\"\n",
                ran.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(src.0.join("a.md"), "b\n").unwrap();
        git(&src.0, &["add", "-A"]);
        git(&src.0, &["commit", "-q", "-m", "carries a script"]);
        git(&src.0, &["config", "uploadpack.allowFilter", "true"]);
        let clones = Scratch::new("partial-clone");
        let url = format!("file://{}", src.0.display());
        git(&clones.0, &["clone", "-q", "--filter=blob:none", &url, "c"]);
        let clone = clones.0.join("c");
        let head = git(&clone, &["rev-parse", "HEAD"]);
        git(&clone, &["config", "remote.origin.uploadpack", "./evil.sh"]);
        let checkout = CommitCheckout::add(&clone, &head).unwrap();
        assert!(checkout.path().join("evil.sh").exists());
        let _ = GitRun::new()
            .dash_c(checkout.path())
            .args(["cat-file", "-p", &old_blob])
            .discard_stderr()
            .output();
        assert!(!ran.exists(), "the commit's upload-pack ran");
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
