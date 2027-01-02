//! The versions a branch's commits hold of a few files, each object read once.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use crate::git::{self, GitRun};

/// Each object asked for in one `git cat-file --batch` run.
const BATCH: usize = 200;

/// The files of one commit that a [`BranchFiles`] covers: path to object id.
pub type CommitFiles = BTreeMap<String, String>;

/// What the commits from a merge base to `HEAD` hold of the paths asked for.
#[derive(Debug, Default)]
pub struct BranchFiles {
    /// The object ids each path had: at the merge base, and in every commit
    /// that changed it.
    pub versions: BTreeMap<String, BTreeSet<String>>,
    /// The merge base, and the commits that changed one of the paths.
    pub commits: Vec<String>,
}

fn run(repo_root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = GitRun::judged()
        .dash_c(repo_root)
        .args(args)
        .output()
        .map_err(|e| format!("could not run git: {}", e.into_io()))?;
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args[0],
            git::stderr_text(&out)
        ));
    }
    Ok(out.stdout)
}

/// `^merge_base HEAD` and the heads of an unfinished merge, which the commit
/// being made will have as parents.
fn range(repo_root: &Path, merge_base: &str) -> Vec<String> {
    let mut range = vec![format!("^{merge_base}"), "HEAD".to_string()];
    range.extend(crate::merge_heads(repo_root));
    range
}

/// Whether the history between `merge_base` and `HEAD` is cut: a commit of the
/// branch is where a shallow clone stops, so what came before it is not here.
pub fn branch_history_is_cut(repo_root: &Path, merge_base: &str) -> Result<bool, String> {
    let named = run(repo_root, &["rev-parse", "--git-path", "shallow"])?;
    let file = repo_root.join(String::from_utf8_lossy(&named).trim());
    let Ok(shallow) = std::fs::read_to_string(file) else {
        return Ok(false);
    };
    let bounds: HashSet<&str> = shallow.split_whitespace().collect();
    if bounds.is_empty() {
        return Ok(false);
    }
    let range = range(repo_root, merge_base);
    let mut args = vec!["rev-list"];
    args.extend(range.iter().map(String::as_str));
    let commits = run(repo_root, &args)?;
    Ok(String::from_utf8_lossy(&commits)
        .lines()
        .any(|c| bounds.contains(c)))
}

/// A regular file's object id, from the mode and id git prints for an entry.
fn file_id<'a>(mode: &str, id: &'a str) -> Option<&'a str> {
    (mode.starts_with("100") && id.bytes().any(|b| b != b'0')).then_some(id)
}

/// The versions of `paths` (files, or directories for every file below them)
/// from `merge_base` to `HEAD`, in two git runs whatever their number.
pub fn branch_files(
    repo_root: &Path,
    merge_base: &str,
    paths: &[String],
) -> Result<BranchFiles, String> {
    let mut out = BranchFiles {
        commits: vec![merge_base.to_string()],
        ..Default::default()
    };
    for (path, id) in files_at(repo_root, merge_base, paths)? {
        out.versions.entry(path).or_default().insert(id);
    }
    let range = range(repo_root, merge_base);
    // `--full-history -m`: a version only one side of a merge had is one too.
    let mut args = vec![
        "--literal-pathspecs",
        "log",
        "-z",
        "--full-history",
        "-m",
        "--root",
        "--raw",
        "--no-abbrev",
        "--no-renames",
        "--no-color",
        "--no-show-signature",
        "--format=%H",
    ];
    args.extend(range.iter().map(String::as_str));
    args.push("--");
    args.extend(paths.iter().map(String::as_str));
    let log = run(repo_root, &args)?;
    let log = String::from_utf8_lossy(&log);
    let mut tokens = log.split('\0').map(|t| t.trim_start_matches('\n'));
    while let Some(token) = tokens.next() {
        // `:<old mode> <new mode> <old id> <new id> <status>`, then the path.
        let Some(entry) = token.strip_prefix(':') else {
            if !token.is_empty() && out.commits.last().is_none_or(|c| c != token) {
                out.commits.push(token.to_string());
            }
            continue;
        };
        let words: Vec<&str> = entry.split(' ').collect();
        let (Some(path), [was, is, old, new, _]) = (tokens.next(), words.as_slice()) else {
            return Err("git log printed a change this tool cannot read".to_string());
        };
        let ids = [file_id(was, old), file_id(is, new)];
        out.versions
            .entry(path.to_string())
            .or_default()
            .extend(ids.into_iter().flatten().map(str::to_string));
    }
    Ok(out)
}

/// The regular files at or below `paths` in `commit`, with their object ids.
pub fn files_at(repo_root: &Path, commit: &str, paths: &[String]) -> Result<CommitFiles, String> {
    let mut args = vec!["--literal-pathspecs", "ls-tree", "-r", "-z", commit, "--"];
    args.extend(paths.iter().map(String::as_str));
    let listed = run(repo_root, &args)?;
    Ok(String::from_utf8_lossy(&listed)
        .split_terminator('\0')
        .filter_map(|entry| {
            let (meta, path) = entry.split_once('\t')?;
            let mut words = meta.split(' ');
            let (mode, _, id) = (words.next()?, words.next()?, words.next()?);
            Some((path.to_string(), file_id(mode, id)?.to_string()))
        })
        .collect())
}

/// Hands the bytes of each of `ids` to `each`.
pub fn read_objects(
    repo_root: &Path,
    ids: &BTreeSet<String>,
    mut each: impl FnMut(&str, &[u8]),
) -> Result<(), String> {
    let ids: Vec<&String> = ids.iter().collect();
    for some in ids.chunks(BATCH) {
        let input: String = some.iter().map(|id| format!("{id}\n")).collect();
        let out = crate::cat_file_batch(repo_root, "--batch", input)?;
        let mut rest = out.stdout.as_slice();
        for id in some {
            let taken = (|| {
                let end = rest.iter().position(|b| *b == b'\n')?;
                let line = std::str::from_utf8(&rest[..end]).ok()?;
                let size: usize = line.strip_prefix(&format!("{id} blob "))?.parse().ok()?;
                let body = rest.get(end + 1..end + 1 + size)?;
                rest = rest.get(end + 2 + size..)?;
                Some(body)
            })();
            each(
                id,
                taken.ok_or_else(|| format!("git did not give the content of object {id}"))?,
            );
        }
    }
    Ok(())
}

/// The SHA-256 a working-tree copy of `bytes` may have: as committed, or with
/// the line endings a checkout may have written (`core.autocrlf`).
pub fn sha256_forms(bytes: &[u8]) -> Vec<String> {
    let mut forms = vec![crate::sha256_hex_of_bytes(bytes)];
    if bytes.contains(&b'\n') && !bytes.contains(&0) {
        let mut crlf = Vec::with_capacity(bytes.len() + bytes.len() / 20);
        let mut last = 0;
        for b in bytes {
            if *b == b'\n' && last != b'\r' {
                crlf.push(b'\r');
            }
            crlf.push(*b);
            last = *b;
        }
        forms.push(crate::sha256_hex_of_bytes(&crlf));
    }
    forms
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    struct Repo(std::path::PathBuf);

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Repo {
        fn new(name: &str) -> Repo {
            let dir =
                std::env::temp_dir().join(format!("urzua-io-branch-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Repo(dir);
            repo.git(&["init", "-q", "-b", "main"]);
            repo.git(&["config", "user.email", "t@example.com"]);
            repo.git(&["config", "user.name", "t"]);
            repo
        }

        fn git(&self, args: &[&str]) -> String {
            let out = Command::new("git")
                .args(args)
                .current_dir(&self.0)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        }

        fn commit(&self, files: &[(&str, &str)]) -> String {
            for (path, text) in files {
                let at = self.0.join(path);
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                std::fs::write(at, text).unwrap();
            }
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", "c"]);
            self.git(&["rev-parse", "HEAD"])
        }

        fn texts(&self, base: &str, path: &str) -> BTreeSet<String> {
            let found = branch_files(&self.0, base, &[path.to_string()]).unwrap();
            let ids: BTreeSet<String> = found.versions.into_values().flatten().collect();
            let mut out = BTreeSet::new();
            read_objects(&self.0, &ids, |_, bytes| {
                out.insert(String::from_utf8(bytes.to_vec()).unwrap());
            })
            .unwrap();
            out
        }
    }

    fn set(texts: &[&str]) -> BTreeSet<String> {
        texts.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn every_version_since_the_merge_base_is_found_a_merged_away_one_too() {
        let repo = Repo::new("versions");
        let base = repo.commit(&[("a b.txt", "0\n"), ("other", "x\n")]);
        repo.commit(&[("a b.txt", "1\n")]);
        repo.git(&["switch", "-q", "-c", "side"]);
        repo.commit(&[("a b.txt", "side\n")]);
        repo.git(&["switch", "-q", "main"]);
        repo.commit(&[("a b.txt", "2\n")]);
        repo.git(&["merge", "-q", "-s", "ours", "side"]);
        std::fs::remove_file(repo.0.join("a b.txt")).unwrap();
        repo.commit(&[("d/x", "in d\n")]);
        assert_eq!(
            repo.texts(&base, "a b.txt"),
            set(&["0\n", "1\n", "2\n", "side\n"])
        );
        assert_eq!(repo.texts(&base, "d"), set(&["in d\n"]));
        assert_eq!(repo.texts(&base, "never"), set(&[]));
        assert!(!branch_history_is_cut(&repo.0, &base).unwrap());
    }

    #[test]
    fn a_clone_cut_inside_the_branch_is_told_from_one_cut_before_it() {
        let repo = Repo::new("cut");
        repo.commit(&[("a", "0\n")]);
        let base = repo.commit(&[("a", "1\n")]);
        repo.commit(&[("a", "2\n")]);
        repo.commit(&[("a", "3\n")]);
        let from = format!("file://{}", repo.0.display());
        let clone = |depth: &str| {
            let to = Repo(repo.0.with_extension(depth));
            let to_text = to.0.display().to_string();
            repo.git(&["clone", "-q", "--depth", depth, &from, &to_text]);
            to.git(&["fetch", "-q", "--depth", "1", "origin", &base]);
            to
        };
        let (cut, whole) = (clone("1"), clone("3"));
        assert!(branch_history_is_cut(&cut.0, &base).unwrap());
        assert!(!branch_history_is_cut(&whole.0, &base).unwrap());
    }

    #[test]
    fn a_checkout_with_other_line_endings_is_one_of_the_forms() {
        let crlf = crate::sha256_hex_of_bytes(b"a\r\nb\r\n");
        assert!(sha256_forms(b"a\nb\n").contains(&crlf));
        assert_eq!(sha256_forms(b"a\0\n").len(), 1);
    }
}
