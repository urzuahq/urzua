//! Whether a path is in a git directory, wherever that is: the `.git` of the
//! checkout, a separate git directory, a submodule's, a bare repository's. Its
//! hooks, its config and the files that say where they are live there. The
//! harness's hooks and the commands that write a file ask the same question.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use urzua_io::git::{apart, GitRun};
use urzua_io::NotRead;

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
        .or_insert_with(|| {
            let mut found = ask(dir).unwrap_or_default();
            // A git hook hands on the repository it runs in, which `dir` need not be in.
            found.extend(apart(dir, || ask(dir)).unwrap_or_default());
            found
        })
        .clone()
}

/// The repositories whose working tree `folder` is in, innermost first, asked
/// once per folder. It need not exist.
pub(crate) fn repositories_around(folder: &Path) -> Vec<PathBuf> {
    static ASKED: Mutex<Option<HashMap<PathBuf, Vec<PathBuf>>>> = Mutex::new(None);
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    asked
        .get_or_insert_with(HashMap::new)
        .entry(folder.to_path_buf())
        .or_insert_with(|| {
            folder
                .ancestors()
                .filter(|top| is_repository(top))
                .filter(|top| {
                    let below = folder.strip_prefix(top).unwrap_or(Path::new(""));
                    !below.iter().next().is_some_and(|n| names_git(Path::new(n)))
                })
                .filter_map(|top| top.canonicalize().ok())
                .collect()
        })
        .clone()
}

/// A folder named `.git` with nothing of git's in it makes no repository.
fn is_repository(top: &Path) -> bool {
    let git = top.join(".git");
    git.is_file()
        || git.is_dir()
            && (git.join("HEAD").exists()
                || crate::discovery::default_config_path(top)
                    .symlink_metadata()
                    .is_ok())
}

/// Whether `folder`, every link followed, is the one in a git directory that git
/// runs the hooks of the repository at `root` from.
pub(crate) fn runs_hooks_from(root: &Path, folder: &Path) -> bool {
    let out = GitRun::new()
        .dash_c(root)
        .args(["rev-parse", "--git-path", "hooks"])
        .discard_stderr()
        .output();
    let Some(out) = out.ok().filter(|o| o.status.success()) else {
        return false;
    };
    let named = root.join(String::from_utf8_lossy(&out.stdout).trim_end_matches('\n'));
    crate::repo_path::follow(&named, crate::repo_path::HOPS).as_deref() == Some(folder)
}

fn ask(dir: &Path) -> Option<Vec<PathBuf>> {
    let out = GitRun::new()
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

/// A file git tracks that is not in the working tree.
pub(crate) struct Kept {
    /// `None` when git names the file and cannot give its text.
    pub(crate) text: Option<String>,
    pub(crate) restore: String,
}

/// What git keeps of the file at `path`, at `HEAD` or in the index, under each
/// name it has in the repository. `None` when git tracks none, or when `root` is
/// no git repository.
pub(crate) fn kept_copy(root: &Path, path: &Path) -> Result<Option<Kept>, String> {
    if !root.join(".git").exists() {
        return Ok(None);
    }
    let git = |args: &[&str]| {
        let run = GitRun::judged().dash_c(root).args(args).capture_stderr();
        let out = run
            .output()
            .map_err(|e| format!("could not run git: {}", e.into_io()))?;
        Ok::<_, String>((out.status.success(), out))
    };
    let names = crate::repo_path::written_names(root, path, crate::repo_path::HOPS);
    let has_commit = git(&["rev-parse", "-q", "--verify", "HEAD^{commit}"])?.0;
    for name in names.iter().filter(|_| has_commit) {
        let text = match urzua_io::read_at_commit_through_links(root, "HEAD", name) {
            Ok(None) => continue,
            Ok(Some(text)) => Some(text),
            // The link is still here, and leads to a folder without the file.
            Err(NotRead::LinkToNothing) if path.parent().is_some_and(Path::is_dir) => continue,
            Err(NotRead::LinkToNothing) => None,
            Err(NotRead::Because(why)) => return Err(why),
        };
        return Ok(Some(Kept {
            text,
            restore: format!("git checkout HEAD -- {}", name.display()),
        }));
    }
    // The folder above may be a link the index holds as one entry.
    let folders = names.iter().filter_map(|n| n.parent());
    let asked: Vec<&Path> = names.iter().map(PathBuf::as_path).chain(folders).collect();
    let mut args = vec!["--literal-pathspecs", "ls-files", "-z", "--"];
    args.extend(
        asked
            .iter()
            .filter_map(|p| p.to_str())
            .filter(|p| !p.is_empty()),
    );
    let (listed, out) = git(&args)?;
    if !listed {
        return Err(format!(
            "git cannot say whether it is tracked: {}",
            urzua_io::git::stderr_text(&out)
        ));
    }
    let listing = String::from_utf8_lossy(&out.stdout).into_owned();
    let Some(name) = listing
        .split('\0')
        .find(|l| asked.iter().any(|p| Path::new(l) == *p))
    else {
        return Ok(None);
    };
    let (read, out) = git(&["show", &format!(":{name}")])?;
    let is_file = names.iter().any(|n| n == Path::new(name));
    Ok(Some(Kept {
        text: (read && is_file).then(|| String::from_utf8_lossy(&out.stdout).into_owned()),
        restore: format!("git checkout -- {name}"),
    }))
}
