//! The one place a revision a person or a workflow names becomes a commit
//! (BUG-318). git resolves a short name to the first of several refs that carry
//! it, a tag or a local branch before a remote branch, so a name alone does not
//! say which was meant.

use std::path::Path;

use crate::git::GitRun;

/// Why a revision names no one commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevisionError {
    /// It names no commit here.
    Unknown,
    /// More than one ref, or a ref and a commit id, answers to it.
    Ambiguous(Vec<String>),
    /// git could not be asked.
    Git(String),
}

/// The commit a revision names, and the ref when it names one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    pub commit: String,
    pub full_ref: Option<String>,
}

/// The places git looks a short name up in, after its own directory.
const PLACES: [(&str, &str); 5] = [
    ("refs/", ""),
    ("refs/tags/", ""),
    ("refs/heads/", ""),
    ("refs/remotes/", ""),
    ("refs/remotes/", "/HEAD"),
];

/// Resolves `rev`: a full ref (`refs/...`) is that ref and nothing else, a whole
/// commit id is that commit whatever refs are called, `HEAD` and its like are
/// git's own, and any other name has to answer to one thing only. A suffix (`~1`,
/// `^{commit}`, `@{1}`) is applied to what the name resolves to.
pub fn resolve_revision(repo_root: &Path, rev: &str) -> Result<Revision, RevisionError> {
    let end = rev
        .find(['~', '^', ':'])
        .into_iter()
        .chain(rev.find("@{"))
        .min()
        .unwrap_or(rev.len());
    let (name, suffix) = rev.split_at(end);
    let commit = |spelled: &str| commit_of(repo_root, spelled);
    if name.is_empty() || name == "@" || is_git_own(name) || is_whole_id(name) {
        return Ok(Revision {
            commit: commit(rev)?,
            full_ref: None,
        });
    }
    let candidates: Vec<String> = if name.starts_with("refs/") {
        vec![name.to_string()]
    } else {
        PLACES
            .iter()
            .map(|(before, after)| format!("{before}{name}{after}"))
            .collect()
    };
    let mut found = existing_refs(repo_root, &candidates)?;
    let id = if name.starts_with("refs/") {
        None
    } else {
        abbreviated_commit(repo_root, name)?
    };
    match (found.len(), id) {
        (0, None) if name.starts_with("refs/") => Err(RevisionError::Unknown),
        (0, _) => Ok(Revision {
            commit: commit(rev)?,
            full_ref: None,
        }),
        (1, None) => {
            let full = found.remove(0);
            Ok(Revision {
                commit: commit(&format!("{full}{suffix}"))?,
                full_ref: suffix.is_empty().then_some(full),
            })
        }
        (_, id) => {
            found.extend(id.map(|id| format!("commit {id}")));
            Err(RevisionError::Ambiguous(found))
        }
    }
}

/// `HEAD`, `MERGE_HEAD` and the like: a file of git's own, read before any ref.
fn is_git_own(name: &str) -> bool {
    name.ends_with("HEAD") && name.bytes().all(|b| b.is_ascii_uppercase() || b == b'_')
}

fn is_hex(name: &str) -> bool {
    name.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_whole_id(name: &str) -> bool {
    matches!(name.len(), 40 | 64) && is_hex(name)
}

fn run(repo_root: &Path, args: &[&str]) -> Result<std::process::Output, RevisionError> {
    GitRun::judged()
        .args(args)
        .cwd(repo_root)
        .output()
        .map_err(|e| RevisionError::Git(format!("could not run git {}: {}", args[0], e.into_io())))
}

fn commit_of(repo_root: &Path, spelled: &str) -> Result<String, RevisionError> {
    let peeled = format!("{spelled}^{{commit}}");
    let out = run(
        repo_root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &peeled,
        ],
    )?;
    let commit = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() && !commit.is_empty() {
        Ok(commit)
    } else {
        Err(RevisionError::Unknown)
    }
}

/// Those of `candidates` that are refs, in git's own order of preference.
fn existing_refs(repo_root: &Path, candidates: &[String]) -> Result<Vec<String>, RevisionError> {
    let mut args = vec!["for-each-ref", "--format=%(refname)"];
    args.extend(candidates.iter().map(String::as_str));
    let out = run(repo_root, &args)?;
    if !out.status.success() {
        return Err(RevisionError::Git(format!(
            "git for-each-ref failed: {}",
            crate::git::stderr_text(&out)
        )));
    }
    let listed = String::from_utf8_lossy(&out.stdout);
    let listed: Vec<&str> = listed.lines().collect();
    Ok(candidates
        .iter()
        .filter(|c| listed.contains(&c.as_str()))
        .cloned()
        .collect())
}

/// The commit an abbreviated id names, when `name` can be one.
fn abbreviated_commit(repo_root: &Path, name: &str) -> Result<Option<String>, RevisionError> {
    if !(4..64).contains(&name.len()) || !is_hex(name) {
        return Ok(None);
    }
    let asked = format!("--disambiguate={}", name.to_ascii_lowercase());
    let out = run(repo_root, &["rev-parse", &asked])?;
    let listed = String::from_utf8_lossy(&out.stdout).to_string();
    for id in listed.lines() {
        let kind = run(repo_root, &["cat-file", "-t", id])?;
        if String::from_utf8_lossy(&kind.stdout).trim() == "commit" {
            return Ok(Some(id.to_string()));
        }
    }
    Ok(None)
}

/// The full ref to pass for `rev` when `matches` all answer to it: the remote
/// branch where there is one, since that is what a base usually is.
pub fn remedy(matches: &[String]) -> &str {
    matches
        .iter()
        .find(|m| m.starts_with("refs/remotes/"))
        .or(matches.first())
        .map_or("", |m| m.trim_start_matches("commit "))
}

pub(crate) fn words(rev: &str, matches: &[String]) -> String {
    format!(
        "'{rev}' names more than one thing here ({}), and git would pick the first: pass the full name of the one meant, for example {}",
        matches.join(", "),
        remedy(matches)
    )
}
