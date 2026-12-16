//! The acceptance and protected-path guardrails of the editor hook (`ADR-89`
//! section 4, `MILE-200`).
//!
//! For an agent, a Write, Edit or MultiEdit that moves a record of a gated type
//! to a gated status, or that writes a gated path, is denied outright. The
//! override of `ADR-78` is a name in an environment variable the agent controls,
//! so it is not accepted for this verdict. A person edits outside the agent
//! harness and is not asked.
//!
//! This is the whole claim: the edit tools are refused. A shell command that
//! writes the same file is not seen here: the post-command check reports a
//! gated status move and a changed protected path afterwards, as a report only,
//! including a change the same command committed. In CI the evidence is
//! authorship, not who decided (`diff.decider-required`).
//!
//! Paths are matched case-insensitively with Unicode case folding, always, on
//! every filesystem: on a case-insensitive one (the macOS default) `.Hooks/x` is
//! the same file as `.hooks/x`, and a gate that read the two as different would be bypassed by
//! changing a letter's case. The cost on a case-sensitive filesystem is that a
//! differently-cased sibling of a protected path is protected too, which is the
//! safe direction. Names are not Unicode-normalised: a decomposed and a
//! composed spelling of one letter stay different paths.
//!
//! A write through a hardlink is judged as the file it shares an inode with
//! (Unix; see [`hardlink_aliases`]).

use std::path::{Path, PathBuf};

use urzua_core::authority::{same_status, Gate};
use urzua_core::config::{Config, RelationRole};
use urzua_core::rules;

use super::protected_judge::{self, Answer};

/// Why an agent's edit is refused, and by which guardrail.
pub(super) struct Denial {
    pub guardrail: &'static str,
    pub reason: String,
    /// Set for a move into a gated status, the one denial a person may answer
    /// in the session when `acceptance.in_session` is `ask`.
    pub gated_move: Option<GatedMove>,
}

/// A move of one record into a status a gate reserves, as read from the
/// record and the configuration.
#[derive(Debug, Clone)]
pub(super) struct GatedMove {
    pub rel: PathBuf,
    pub record_type: String,
    pub field: String,
    /// The status it leaves; `None` for a record filed straight at the gated one.
    pub from: Option<String>,
    pub to: String,
    pub group: String,
    pub gate: String,
}

fn status_of(config: &Config, rel: &Path, text: &str) -> Option<(String, String)> {
    let record = crate::discovery::parse_prospective_record(config, rel, text).ok()?;
    let field = rules::relation_field_name(config, &record.record_type, RelationRole::Status);
    let status = urzua_core::authority::gate_status(&record.header, field)?.to_string();
    Some((record.record_type.clone(), status))
}

/// The status the record holds before this edit: the copy on disk, else the
/// copy at `HEAD`, else none (a new record).
fn status_before(repo_root: &Path, config: &Config, rel: &Path) -> Option<Option<String>> {
    let text = match std::fs::read_to_string(repo_root.join(rel)) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            match urzua_io::read_at_commit_if_present(repo_root, "HEAD", rel) {
                Ok(t) => t,
                Err(_) => return None,
            }
        }
        Err(_) => return None,
    };
    match text {
        None => Some(None),
        Some(text) => Some(status_of(config, rel, &text).map(|(_, s)| s)),
    }
}

/// The path gate that covers `rel`, compared with Unicode case folding.
pub(super) fn protected_gate<'a>(
    authority: &'a urzua_core::authority::AuthorityDecl,
    rel: &Path,
) -> Option<&'a Gate> {
    let folded = fold_path(&rel.to_string_lossy());
    authority
        .gates
        .iter()
        .filter(|g| g.is_path_gate())
        .find(|g| {
            g.paths
                .iter()
                .any(|e| rules::path_matches_entry(Path::new(&folded), &fold_path(e)))
        })
}

/// Unicode case folding, for comparing a path with a gate entry: each
/// character upper-cased then lower-cased, which folds `\u{df}` to `ss`, a
/// final sigma to sigma and the Kelvin sign to `k` as well as the ASCII letters.
pub(super) fn fold_path(text: &str) -> String {
    text.chars()
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
        .collect()
}

/// `rel` with a leading record directory spelled as the configuration spells
/// it, when `rel` spells it in another case (Unicode case folding):
/// `Docs/adr/x.md` is `docs/adr/x.md` on a case-insensitive filesystem. A path
/// under no declared directory is returned as it is.
pub(super) fn fold_to_declared_dir(config: &Config, rel: &Path) -> PathBuf {
    let text = rel.to_string_lossy();
    for t in config.record_types.values() {
        for dir in std::iter::once(&t.dir).chain(t.extra_dirs.iter()) {
            let dir = dir.trim_end_matches('/');
            if dir.is_empty() {
                continue;
            }
            let want = fold_path(dir);
            // The prefix may be a different number of bytes than `dir` once
            // folded, so try each place a component could end.
            for (n, _) in text.match_indices('/') {
                if n > 0 && fold_path(&text[..n]) == want {
                    return PathBuf::from(format!("{dir}{}", &text[n..]));
                }
            }
        }
    }
    rel.to_path_buf()
}

/// The files under the path-gate `entries` (relative to `root`), sorted, and
/// whether the walk stopped at its cap (`harness.limits.gate_walk_files`). A plain entry names a file or a
/// directory; a glob entry is walked from the directory before its first glob
/// character. `.git` is never entered and a symlinked directory is not followed.
pub(super) fn walk_entries(root: &Path, entries: &[String]) -> (Vec<String>, bool) {
    let cap = super::limits::get(urzua_core::harness::limits::GATE_WALK_FILES);
    let mut found = std::collections::BTreeSet::new();
    let mut visited = 0usize;
    let mut truncated = false;
    for entry in entries {
        let trimmed = entry.trim().trim_end_matches('/');
        // An empty or `.` entry covers nothing (see `path_is_published`).
        if trimmed.is_empty() || trimmed == "." {
            continue;
        }
        let glob = rules::is_path_glob(trimmed);
        let start = if glob {
            let mut prefix = PathBuf::new();
            for part in trimmed.split('/') {
                if rules::is_path_glob(part) {
                    break;
                }
                prefix.push(part);
            }
            prefix
        } else {
            PathBuf::from(trimmed)
        };
        let mut stack = vec![start];
        while let Some(rel) = stack.pop() {
            if visited >= cap {
                truncated = true;
                break;
            }
            visited += 1;
            let abs = root.join(&rel);
            let Ok(meta) = std::fs::symlink_metadata(&abs) else {
                continue;
            };
            if meta.is_dir() {
                if rel.file_name().is_some_and(|n| n == ".git") {
                    continue;
                }
                if let Ok(read) = std::fs::read_dir(&abs) {
                    for child in read.flatten() {
                        stack.push(rel.join(child.file_name()));
                    }
                }
            } else if !glob || rules::path_matches_entry(&rel, trimmed) {
                found.insert(rel.to_string_lossy().to_string());
            }
        }
    }
    (found.into_iter().collect(), truncated)
}

/// The files and directories the harness maintains itself, which an agent's
/// edit tools must not write while the `protected-paths` guardrail is on: the
/// post-command baselines under `.urzua/cache` (a baseline written ahead of a
/// change disarms the report), the lock, the declared override log (its
/// `Reviewed-by` column is a person's review, and a row is appended only by the
/// override path of the editor hook, which writes it from the engine, not
/// through an edit tool), and the git hooks and configuration (a
/// `core.hooksPath` turns the commit layer off). They are not in the authority
/// table, so CI's `diff.decider-required` does not ask a decider for the
/// override rows an ordinary override appends.
pub(super) fn engine_owned(override_log: Option<&str>) -> Vec<String> {
    let mut owned: Vec<String> = [
        ".urzua/cache",
        super::lock::LOCK_PATH,
        // The whole git directory: its hooks, its config, the hook's claims
        // under `urzua`, and the `commondir` files that say where all of those
        // are. The walk for hard links never enters `.git`
        // itself, so the parts a link could reach are named as well.
        ".git",
        ".git/hooks",
        ".git/config",
        ".git/urzua",
    ]
    .iter()
    .map(|p| p.to_string())
    .collect();
    if let Some(log) = override_log.map(|l| l.trim().trim_end_matches('/')) {
        if !log.is_empty() {
            owned.push(log.to_string());
        }
    }
    owned
}

/// The engine-owned entry that covers `rel`, compared with Unicode case folding.
fn owned_entry(config: &Config, rel: &Path) -> Option<String> {
    let folded = fold_path(&rel.to_string_lossy());
    // A `.git` anywhere on the path: a nested or linked worktree's pointer
    // file, or a git directory below the root.
    if folded.split('/').any(|c| c == ".git") {
        return Some(".git".to_string());
    }
    engine_owned(config.override_log.as_deref())
        .into_iter()
        .find(|e| rules::path_matches_entry(Path::new(&folded), &fold_path(e)))
}

/// The refusal of an edit-tool write inside the git directory or the common
/// directory of the repository that holds `path`, wherever those are: a
/// separate git directory, a symlinked `.git`, a submodule's or a bare
/// repository's. Its hooks and config are there, and a `commondir` file there
/// says where they are. Only while `protected-paths` is on.
pub(super) fn git_dir_denial(config: &Config, path: &Path) -> Option<Denial> {
    if !config.harness.as_ref()?.enabled("protected-paths") {
        return None;
    }
    git_dir_refusal(path)
}

/// [`git_dir_denial`] whatever the configuration says; the caller has read
/// that `protected-paths` is on.
pub(super) fn git_dir_refusal(path: &Path) -> Option<Denial> {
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
    let real = dir.canonicalize().ok()?.join(rest);
    let out = urzua_io::git::GitRun::new()
        .dash_c(&dir)
        .args(["rev-parse", "--absolute-git-dir", "--git-common-dir"])
        .discard_stderr()
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let text = String::from_utf8(out.stdout).ok()?;
    let inside = text.lines().find_map(|line| {
        let p = PathBuf::from(line);
        let p = if p.is_absolute() { p } else { dir.join(p) };
        let p = p.canonicalize().ok()?;
        (real.starts_with(&p)).then_some(p)
    })?;
    Some(Denial {
        gated_move: None,
        guardrail: "protected-paths",
        reason: format!(
            "{} is inside the git directory {} (its hooks, config and the files that say where they are); an agent's edit through the edit tools is refused. A person edits it outside the agent harness",
            path.display(),
            inside.display()
        ),
    })
}

/// The path-gate entries of the table (every protected path).
pub(super) fn protected_entries(config: &Config) -> Vec<String> {
    let Some(authority) = config.authority.as_ref() else {
        return Vec::new();
    };
    authority
        .gates
        .iter()
        .filter(|g| g.is_path_gate())
        .flat_map(|g| g.paths.iter().cloned())
        .collect()
}

/// The record directories of the types a status gate names.
pub(super) fn gated_record_dirs(config: &Config) -> Vec<String> {
    let Some(authority) = config.authority.as_ref() else {
        return Vec::new();
    };
    authority
        .gated_types()
        .into_iter()
        .filter_map(|t| config.record_types.get(t))
        .flat_map(|t| t.all_dirs().map(|d| d.trim_end_matches('/').to_string()))
        .collect()
}

/// The names (relative to `root`) of the protected files and gated records
/// that are the same file as `path` through a hard link: a write to the alias
/// writes them. Empty when `path` has no other link, does not exist, or off
/// Unix, where the limit is documented instead. Looked up only for a file that
/// has more than one link, so an ordinary edit pays nothing.
#[cfg(unix)]
pub(super) fn hardlink_aliases(
    root: &Path,
    path: &Path,
    entries: &[String],
    record_dirs: &[String],
) -> Vec<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => return Vec::new(),
        }
    };
    let Ok(meta) = std::fs::metadata(&abs) else {
        return Vec::new();
    };
    if !meta.is_file() || meta.nlink() < 2 {
        return Vec::new();
    }
    let (dev, ino) = (meta.dev(), meta.ino());
    // Whole directories for a record type: its files are all gated candidates.
    let mut roots: Vec<String> = entries.to_vec();
    roots.extend(record_dirs.iter().cloned());
    walk_entries(root, &roots)
        .0
        .into_iter()
        .filter(|rel| {
            std::fs::metadata(root.join(rel)).is_ok_and(|m| m.dev() == dev && m.ino() == ino)
        })
        .map(PathBuf::from)
        .collect()
}

/// Windows has no inode to compare through `std` without more than this
/// module should carry: a write through a hard link is judged by its own name.
#[cfg(not(unix))]
pub(super) fn hardlink_aliases(
    _root: &Path,
    _path: &Path,
    _entries: &[String],
    _record_dirs: &[String],
) -> Vec<PathBuf> {
    Vec::new()
}

fn gate_summary(gate: &Gate) -> String {
    format!("gate: {}, by '{}'", gate.describe(), gate.by)
}

/// An edit that takes a record out of a gate's statuses (`ADR-89` amendment of
/// 2026-11-14, leaving a gate): blanking it, stripping its header, or moving it
/// to a status that gate does not name has a deletion's outcome, so it is
/// denied the same way. A move to another status the same gate names is judged
/// as a move by the caller.
fn judge_leaving(
    repo_root: &Path,
    config: &Config,
    authority: &urzua_core::authority::AuthorityDecl,
    rel: &Path,
    content: &str,
) -> Option<Denial> {
    let record = crate::discovery::parse_prospective_record(config, rel, content).ok()?;
    let Some(Some(before)) = status_before(repo_root, config, rel) else {
        return None;
    };
    let field = rules::relation_field_name(config, &record.record_type, RelationRole::Status);
    let now = urzua_core::authority::gate_status(&record.header, field);
    let gate = authority.gates.iter().find(|g| {
        g.record_type.as_deref() == Some(record.record_type.as_str())
            && g.to.iter().any(|t| same_status(t, &before))
            && !now.is_some_and(|n| g.to.iter().any(|t| same_status(t, n)))
    })?;
    let what = match now {
        Some(now) => format!("moves {} from {field} '{before}' to '{now}'", rel.display()),
        None => format!(
            "leaves {} with no readable {field} (it was '{before}'): blanking a record or stripping its header",
            rel.display()
        ),
    };
    Some(Denial {
        gated_move: None,
        guardrail: "acceptance",
        reason: format!(
            "this edit {what}, taking it out of a gated status, which has a deletion's outcome and which the authority table reserves for a decider ({}); an agent cannot make it through the edit tools",
            gate_summary(gate)
        ),
    })
}

/// Whether an agent's edit to a protected `rel` is refused, not only reported
/// after it: every protected path, unless `refuse_at_edit` names the ones that are.
fn refused_at_edit(harness: &urzua_core::harness::HarnessDecl, rel: &Path) -> bool {
    let Some(entries) = harness.refuse_at_edit() else {
        return true;
    };
    let folded = fold_path(&rel.to_string_lossy());
    entries
        .iter()
        .any(|e| rules::path_matches_entry(Path::new(&folded), &fold_path(e)))
}

/// What the protected-paths judge is told about an edit beyond its path
/// (`MILE-439`).
#[derive(Clone, Copy, Default)]
pub(super) struct Call<'a> {
    /// The edit tool, as the request names it.
    pub tool: Option<&'a str>,
    /// The proposed content; `None` where the request carries none.
    pub after: Option<&'a str>,
    /// The configuration file, repository-relative.
    pub config_rel: Option<&'a Path>,
}

/// The path gate that covers `rel` and the entry of it that matched.
fn protected_entry<'a>(
    authority: &'a urzua_core::authority::AuthorityDecl,
    rel: &Path,
) -> Option<(&'a Gate, &'a str)> {
    let gate = protected_gate(authority, rel)?;
    let folded = fold_path(&rel.to_string_lossy());
    let entry = gate
        .paths
        .iter()
        .find(|e| rules::path_matches_entry(Path::new(&folded), &fold_path(e)))?;
    Some((gate, entry.as_str()))
}

fn owned_denial(config: &Config, rel: &Path) -> Option<Denial> {
    let entry = owned_entry(config, rel)?;
    Some(Denial {
        gated_move: None,
        guardrail: "protected-paths",
        reason: format!(
            "{} is kept by urzua itself ({entry}: the post-command baselines, the harness lock, the override log, the git directory and any .git pointer file); an agent's edit through the edit tools is refused, because a change there would disarm a report or a review. urzua writes it; a person edits it outside the agent harness",
            rel.display()
        ),
    })
}

/// Judges one edit against the loaded `authority` table. `None` means the gates
/// have nothing to say; the ordinary editor-hook judgement still follows. An
/// edit to a protected path the protected-paths judge allowed adds its report
/// line to `notes` and goes on to the other gates.
pub(super) fn judge(
    repo_root: &Path,
    config: &Config,
    rel: &Path,
    content: &str,
    call: Call<'_>,
    notes: &mut Vec<String>,
) -> Option<Denial> {
    let (harness, authority) = (config.harness.as_ref()?, config.authority.as_ref()?);
    if harness.enabled("protected-paths") && refused_at_edit(harness, rel) {
        if let Some((gate, entry)) = protected_entry(authority, rel) {
            let refusal = Denial {
                gated_move: None,
                guardrail: "protected-paths",
                reason: format!(
                    "{} is a protected path ({}); only that decider group may change it, and an agent's edit through the edit tools is refused",
                    rel.display(),
                    gate_summary(gate)
                ),
            };
            let Some(decl) = harness.protected_judge() else {
                return Some(refusal);
            };
            // urzua's own files are never put to the judge.
            if let Some(owned) = owned_denial(config, rel) {
                return Some(owned);
            }
            match judge_protected(repo_root, config, decl, (rel, gate, entry), call) {
                None => {
                    return Some(Denial {
                        reason: format!("{}; the judge is not asked about an edit that changes the configuration's harness or authority block", refusal.reason),
                        ..refusal
                    })
                }
                Some(Answer::Allow(reason)) => notes.push(format!(
                    "protected-paths: {} allowed by the judge: {reason}",
                    rel.display()
                )),
                Some(Answer::Escalate(reason)) => {
                    let mut denial = Denial {
                        gated_move: None,
                        guardrail: "protected-paths",
                        reason: format!(
                            "{} is a protected path ({}), and the judge escalated it: {reason}; a decider must approve this",
                            rel.display(),
                            gate_summary(gate)
                        ),
                    };
                    // Where the same edit is a gated move a person may answer
                    // in the session, it takes that route.
                    if harness.in_session() == urzua_core::harness::InSession::Ask {
                        if let Some(acc) = judge_acceptance(repo_root, config, rel, content) {
                            if acc.gated_move.is_some() {
                                denial.reason = format!("{}; {}", denial.reason, acc.reason);
                                denial.gated_move = acc.gated_move;
                            }
                        }
                    }
                    return Some(denial);
                }
                Some(Answer::Refuse(reason)) => {
                    return Some(Denial {
                        gated_move: None,
                        guardrail: "protected-paths",
                        reason: format!(
                            "{} is a protected path ({}), and the judge refused it: {reason}",
                            rel.display(),
                            gate_summary(gate)
                        ),
                    })
                }
            }
        }
    }
    if harness.enabled("protected-paths") {
        if let Some(owned) = owned_denial(config, rel) {
            return Some(owned);
        }
    }
    judge_acceptance(repo_root, config, rel, content)
}

/// The judge's answer for an agent's edit of a protected `rel`; `None` for an
/// edit of the configuration file that changes its `harness` or `authority`
/// block, which is not put to the judge.
fn judge_protected(
    repo_root: &Path,
    config: &Config,
    decl: &urzua_core::harness::JudgeDecl,
    (rel, gate, entry): (&Path, &Gate, &str),
    call: Call<'_>,
) -> Option<Answer> {
    let before = match std::fs::read(repo_root.join(rel)) {
        Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            let why = format!(
                "the judge could not be asked: {} could not be read ({e})",
                rel.display()
            );
            return Some(match decl.on_error {
                urzua_core::harness::JudgeOnError::Escalate => Answer::Escalate(why),
                urzua_core::harness::JudgeOnError::Refuse => Answer::Refuse(why),
            });
        }
    };
    let is_config = call
        .config_rel
        .is_some_and(|c| fold_path(&c.to_string_lossy()) == fold_path(&rel.to_string_lossy()));
    if is_config && protected_judge::config_blocks_differ(before.as_deref(), call.after) {
        return None;
    }
    Some(protected_judge::ask(
        repo_root,
        config,
        decl,
        &protected_judge::Subject {
            rel,
            tool: protected_judge::tool_name(call.tool),
            actor: "agent",
            entry,
            by: &gate.by,
            before: before.as_deref(),
            after: call.after,
        },
    ))
}

/// The acceptance gate's judgement of one edit: a move into, or out of, a
/// gated status.
fn judge_acceptance(
    repo_root: &Path,
    config: &Config,
    rel: &Path,
    content: &str,
) -> Option<Denial> {
    let (harness, authority) = (config.harness.as_ref()?, config.authority.as_ref()?);
    if harness.enabled("acceptance") && authority.has_status_gate() {
        let folded = fold_to_declared_dir(config, rel);
        let rel = folded.as_path();
        if let Some(denial) = judge_leaving(repo_root, config, authority, rel, content) {
            return Some(denial);
        }
        let (record_type, status) = status_of(config, rel, content)?;
        let gate = authority.status_gates(&record_type, &status).next()?;
        let field = rules::relation_field_name(config, &record_type, RelationRole::Status);
        // An edit that leaves the status where it was is not a move; any other
        // edit to a gated status, a record filed straight at it included, is.
        let before = status_before(repo_root, config, rel);
        let from = match &before {
            Some(Some(before)) if same_status(before, &status) => return None,
            Some(Some(before)) => format!("moves {} from {field} '{before}' to '{status}'", rel.display()),
            Some(None) => format!("files {} already at {field} '{status}'", rel.display()),
            None => format!(
                "sets {} to {field} '{status}' (the copy it replaces could not be read, so it is treated as a move)",
                rel.display()
            ),
        };
        // A copy that could not be read is no move a person can be shown.
        let gated_move = before.map(|from| GatedMove {
            rel: rel.to_path_buf(),
            record_type: record_type.clone(),
            field: field.to_string(),
            from,
            to: status.clone(),
            group: gate.by.clone(),
            gate: gate_summary(gate),
        });
        return Some(Denial {
            gated_move,
            guardrail: "acceptance",
            reason: format!(
                "this edit {from}, a move the authority table reserves for a decider ({}); an agent cannot make it through the edit tools",
                gate_summary(gate)
            ),
        });
    }
    None
}

/// One status gate as the post-command baseline remembers it, so a gate the
/// command removed or narrowed still judges the move it was meant to stop.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct StatusGateEntry {
    pub record_type: String,
    pub to: Vec<String>,
    pub by: String,
}

/// The status gates in force: none unless the `acceptance` guardrail is on.
pub(super) fn status_gate_entries(config: &Config) -> Vec<StatusGateEntry> {
    let (Some(harness), Some(authority)) = (config.harness.as_ref(), config.authority.as_ref())
    else {
        return Vec::new();
    };
    if !harness.enabled("acceptance") {
        return Vec::new();
    }
    authority
        .gates
        .iter()
        .filter_map(|g| {
            Some(StatusGateEntry {
                record_type: g.record_type.clone()?,
                to: g.to.clone(),
                by: g.by.clone(),
            })
        })
        .collect()
}

/// The `(type, status)` pairs `old` gated that `now` does not: a gate removed,
/// narrowed, or lost to the guardrail being switched off. One line each.
pub(super) fn lost_status_gates(old: &[StatusGateEntry], now: &[StatusGateEntry]) -> Vec<String> {
    old.iter()
        .filter_map(|o| {
            let lost: Vec<&str> =
                o.to.iter()
                    .map(String::as_str)
                    .filter(|s| {
                        !now.iter().any(|n| {
                            n.record_type == o.record_type && n.to.iter().any(|t| same_status(t, s))
                        })
                    })
                    .collect();
            (!lost.is_empty()).then(|| format!("type {} to {}", o.record_type, lost.join(", ")))
        })
        .collect()
}

/// One change the post-command check reports: the path, the guardrail whose
/// gate it falls under, what the command did, and the gate (empty when the
/// change is to the gates themselves).
#[derive(Debug, Clone)]
pub(super) struct GateEvent {
    pub path: String,
    pub guardrail: &'static str,
    pub act: String,
    pub gate: String,
}

impl GateEvent {
    /// The event as one self-contained line at `level`.
    pub fn line(&self, level: &str) -> String {
        let gate = if self.gate.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.gate)
        };
        format!(
            "  {} [{}] {level}: the command {}{gate}. It was not prevented; CI's diff.decider-required checks who made it.",
            self.path, self.guardrail, self.act
        )
    }
}

/// After a command has already run: the report line for a record whose status
/// on disk is a gated one that `base` did not hold (a new record, or one at
/// another status), else `None`. `base` is `HEAD`, or the commit the last
/// post-command check saw when the command committed. It judges the table as
/// [`judge`] does, and also the gates the baseline held (`baseline`): a gate
/// the command removed or narrowed, or the guardrail it switched off, still
/// reports the move it was meant to stop. It only describes; the post-command
/// check reports it and never blocks.
pub(super) fn gated_move_report(
    repo_root: &Path,
    config: &Config,
    rel: &Path,
    base: &str,
    baseline: &[StatusGateEntry],
) -> Option<GateEvent> {
    let folded = fold_to_declared_dir(config, rel);
    let rel = folded.as_path();
    let content = std::fs::read_to_string(repo_root.join(rel)).ok()?;
    let (record_type, status) = status_of(config, rel, &content)?;
    let current = status_gate_entries(config)
        .into_iter()
        .find(|g| g.record_type == record_type && g.to.iter().any(|t| same_status(t, &status)))
        .map(|g| {
            format!(
                "gate: type {} to {}, by '{}'",
                g.record_type,
                g.to.join(", "),
                g.by
            )
        });
    let summary = current.or_else(|| {
        baseline
            .iter()
            .find(|g| g.record_type == record_type && g.to.iter().any(|t| same_status(t, &status)))
            .map(|g| {
                format!(
                    "gate: type {} to {}, by '{}', no longer in the configuration",
                    g.record_type,
                    g.to.join(", "),
                    g.by
                )
            })
    })?;
    let field = rules::relation_field_name(config, &record_type, RelationRole::Status);
    let before = match urzua_io::read_at_commit_if_present(repo_root, base, rel) {
        Ok(Some(text)) => match status_of(config, rel, &text) {
            Some((_, before)) if same_status(&before, &status) => return None,
            Some((_, before)) => format!("moved {} from {field} '{before}' to '{status}'", rel.display()),
            None => format!("set {} to {field} '{status}'", rel.display()),
        },
        Ok(None) => format!("filed {} already at {field} '{status}'", rel.display()),
        Err(_) => format!(
            "set {} to {field} '{status}' (its copy at {base} could not be read, so it is treated as a move)",
            rel.display()
        ),
    };
    Some(GateEvent {
        path: rel.display().to_string(),
        guardrail: "acceptance",
        act: format!("{before}, a move the authority table reserves for a decider"),
        gate: summary,
    })
}

/// The identity a rename keeps: a record's `Stable-Id` and record id.
pub(super) type RecordIdentity = (String, String);

/// The `(Stable-Id, record id)` of the record at `rel` holding `text`, `None`
/// when it has either missing.
pub(super) fn record_identity(config: &Config, rel: &Path, text: &str) -> Option<RecordIdentity> {
    let record = crate::discovery::parse_prospective_record(config, rel, text).ok()?;
    rules::rename_identity(&record)
}

/// After a command has already run: the report line for a record it deleted
/// whose status at `base` was one a gate names (`ADR-89` amendment of
/// 2026-11-10, deletions), else `None`. A record that pairs with one of
/// `survivors` (the same `Stable-Id` and record id) is a rename, not a
/// deletion. Describes only, like [`gated_move_report`].
pub(super) fn gated_deletion_report(
    repo_root: &Path,
    config: &Config,
    rel: &Path,
    base: &str,
    baseline: &[StatusGateEntry],
    survivors: &[RecordIdentity],
) -> Option<GateEvent> {
    let folded = fold_to_declared_dir(config, rel);
    let rel = folded.as_path();
    let text = urzua_io::read_at_commit_if_present(repo_root, base, rel)
        .ok()
        .flatten()?;
    let (record_type, status) = status_of(config, rel, &text)?;
    let summary = status_gate_entries(config)
        .iter()
        .chain(baseline)
        .find(|g| g.record_type == record_type && g.to.iter().any(|t| same_status(t, &status)))
        .map(|g| {
            format!(
                "gate: type {} to {}, by '{}'",
                g.record_type,
                g.to.join(", "),
                g.by
            )
        })?;
    if record_identity(config, rel, &text).is_some_and(|id| survivors.contains(&id)) {
        return None;
    }
    let field = rules::relation_field_name(config, &record_type, RelationRole::Status);
    Some(GateEvent {
        path: rel.display().to_string(),
        guardrail: "acceptance",
        act: format!(
            "deleted {} while {field} was '{status}', a move the authority table reserves for a decider",
            rel.display()
        ),
        gate: summary,
    })
}

/// After a command has already run: the report line for a path under a
/// protected-paths gate that the command changed (written, created, deleted or
/// committed), else `None`. A report only, like [`gated_move_report`]; the
/// command was not prevented.
pub(super) fn protected_change_report(
    config: &Config,
    rel: &Path,
    deleted: bool,
) -> Option<GateEvent> {
    let (harness, authority) = (config.harness.as_ref()?, config.authority.as_ref()?);
    if !harness.enabled("protected-paths") {
        return None;
    }
    let gate = protected_gate(authority, rel)?;
    Some(GateEvent {
        path: rel.display().to_string(),
        guardrail: "protected-paths",
        act: format!(
            "{} a protected path",
            if deleted { "deleted" } else { "changed" }
        ),
        gate: gate_summary(gate),
    })
}

/// The report line for a path the previous baseline protected through one of
/// `baseline` (entries of the configuration as it was), for a gate the command
/// removed. `None` when no baseline entry covers the path.
pub(super) fn baseline_protected_report(
    rel: &Path,
    deleted: bool,
    baseline: &[String],
) -> Option<GateEvent> {
    let folded = fold_path(&rel.to_string_lossy());
    let entry = baseline
        .iter()
        .find(|e| rules::path_matches_entry(Path::new(&folded), &fold_path(e)))?;
    Some(GateEvent {
        path: rel.display().to_string(),
        guardrail: "protected-paths",
        act: format!(
            "{} a path the previous configuration protected",
            if deleted { "deleted" } else { "changed" }
        ),
        gate: format!("gate path '{entry}', no longer in the configuration"),
    })
}

/// What the raw configuration says about the gates when it does not load, read
/// leniently so a broken file does not silently turn a denying gate into an
/// allowing one (`ADR-89` section 3).
pub(super) struct RawGates {
    /// The protected-paths guardrail, when enabled and set to deny (its default
    /// is allow).
    pub protected: bool,
    /// The acceptance guardrail, when enabled and set to deny.
    pub acceptance: bool,
    pub paths: Vec<String>,
    /// The directories (the directory and every extra directory) of the types
    /// a status gate names.
    pub gated_dirs: Vec<String>,
    /// The files the harness maintains itself (`engine_owned`).
    pub owned: Vec<String>,
}

pub(super) fn raw_gates(config_text: &str) -> Option<RawGates> {
    let value: yaml_serde::Value =
        yaml_serde::from_str(urzua_core::config::strip_bom(config_text)).ok()?;
    let guardrail = |name: &str| -> bool {
        let Some(g) = value
            .get("harness")
            .and_then(|h| h.get("guardrails"))
            .and_then(|g| g.get(name))
        else {
            return false;
        };
        let enabled = g.get("enabled").and_then(|e| e.as_bool()).unwrap_or(false);
        let deny = match g.get("on_unjudged") {
            None | Some(yaml_serde::Value::Null) => urzua_core::harness::guardrail_info(name)
                .is_some_and(|i| i.default_on_unjudged == urzua_core::harness::OnUnjudged::Deny),
            Some(o) => o.as_str() != Some("allow"),
        };
        enabled && deny
    };
    let gates = value
        .get("authority")
        .and_then(|a| a.get("gates"))
        .and_then(|g| g.as_sequence())
        .cloned()
        .unwrap_or_default();
    let mut raw = RawGates {
        protected: guardrail("protected-paths"),
        acceptance: guardrail("acceptance"),
        paths: Vec::new(),
        gated_dirs: Vec::new(),
        owned: engine_owned(value.get("override_log").and_then(|l| l.as_str())),
    };
    for gate in &gates {
        if let Some(paths) = gate.get("paths").and_then(|p| p.as_sequence()) {
            raw.paths
                .extend(paths.iter().filter_map(|p| p.as_str().map(str::to_string)));
        }
        if let Some(t) = gate.get("type").and_then(|t| t.as_str()) {
            let declared = value.get("record_types").and_then(|r| r.get(t));
            let dirs = declared
                .and_then(|r| r.get("dir"))
                .and_then(|d| d.as_str())
                .into_iter()
                .chain(
                    declared
                        .and_then(|r| r.get("extra_dirs"))
                        .and_then(|d| d.as_sequence())
                        .into_iter()
                        .flatten()
                        .filter_map(|d| d.as_str()),
                );
            for dir in dirs {
                raw.gated_dirs.push(dir.trim_end_matches('/').to_string());
            }
        }
    }
    Some(raw)
}

impl RawGates {
    /// Whether the edit is one the unreadable configuration cannot be trusted
    /// to allow: a gated path, the configuration itself, or a record in a gated
    /// type's directory.
    pub fn covers(&self, rel: &Path, config_rel: Option<&Path>) -> Option<&'static str> {
        let folded = fold_path(&rel.to_string_lossy());
        let folded = Path::new(&folded);
        if self.protected
            && (config_rel
                .is_some_and(|c| fold_path(&c.to_string_lossy()) == folded.to_string_lossy())
                || self
                    .paths
                    .iter()
                    .any(|e| rules::path_matches_entry(folded, &fold_path(e)))
                || self
                    .owned
                    .iter()
                    .any(|e| rules::path_matches_entry(folded, &fold_path(e))))
        {
            return Some("protected-paths");
        }
        if self.acceptance {
            // Anywhere under a gated type's directory, not only a direct child.
            let under = |d: &String| rules::path_matches_entry(folded, &fold_path(d));
            if self.gated_dirs.iter().any(under) {
                return Some("acceptance");
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_gates_reads_an_unset_on_unjudged_as_each_guardrails_default_and_an_unknown_value_as_deny(
    ) {
        let raw = |g: &str| raw_gates(&format!("harness:\n  guardrails:\n{g}")).unwrap();
        let r = raw("    protected-paths: {enabled: true}\n    acceptance: {enabled: true}\n");
        assert!(!r.protected);
        assert!(r.acceptance);
        let r = raw("    protected-paths: {enabled: true, on_unjudged: Allow}\n");
        assert!(r.protected);
        let r = raw("    protected-paths: {enabled: true, on_unjudged: deny}\n");
        assert!(r.protected);
    }

    const RAW: &str = "override_log: .urzua/log.md\nrecord_types:\n  adr:\n    dir: docs/adr\n    extra_dirs: [docs/old/adr]\nharness:\n  guardrails:\n    acceptance: {enabled: true}\n    protected-paths: {enabled: true, on_unjudged: deny}\nauthority:\n  gates:\n    - {type: adr, to: [Accepted], by: m}\n    - {paths: [.hooks], by: m}\n";

    #[test]
    fn an_unreadable_configuration_still_covers_extra_dirs_subdirectories_and_what_the_harness_keeps(
    ) {
        let raw = raw_gates(RAW).expect("the raw configuration reads");
        for rel in [
            "docs/adr/ADR-1-a.md",
            "docs/adr/nested/ADR-1-a.md",
            "docs/old/adr/ADR-2-b.md",
            "docs/old/adr/deeper/ADR-2-b.md",
        ] {
            assert_eq!(
                raw.covers(Path::new(rel), None),
                Some("acceptance"),
                "{rel}"
            );
        }
        for rel in [
            ".urzua/cache/post-command.json",
            ".urzua/harness.lock",
            ".urzua/log.md",
            ".git/hooks/pre-commit",
            ".git/config",
            ".hooks/settings.json",
        ] {
            assert_eq!(
                raw.covers(Path::new(rel), None),
                Some("protected-paths"),
                "{rel}"
            );
        }
        assert_eq!(raw.covers(Path::new("docs/other/x.md"), None), None);
        assert_eq!(raw.covers(Path::new("docs/adrx/x.md"), None), None);
    }

    #[test]
    fn the_gate_walk_stops_at_its_floor_and_a_raised_cap_walks_further() {
        let root = std::env::temp_dir().join(format!("urzua-walk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("g")).unwrap();
        for n in 0..50_010 {
            std::fs::File::create(root.join("g").join(n.to_string())).unwrap();
        }
        let entries = ["g".to_string()];
        let (found, truncated) = walk_entries(&root, &entries);
        assert!(truncated);
        assert_eq!(found.len(), 49_999);
        crate::harness::limits::raise_for_test("gate_walk_files", 60_000);
        let (found, truncated) = walk_entries(&root, &entries);
        assert!(!truncated);
        assert_eq!(found.len(), 50_010);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
