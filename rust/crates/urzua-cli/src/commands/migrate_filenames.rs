//! `urzua migrate filenames` (MILE-134, SPEC-14): rename a corpus's record files to the
//! filename convention each type declares, and rewrite the citations of the renamed
//! paths. The plan is `urzua_core::migrate_filenames`; this module reads the corpus,
//! writes under the lock `fix --apply` takes, and reports.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::migrate_filenames::{
    plan, Citation, FilenamePlan, PlanInput, Rename, Skipped, StalePin, Unrewritten,
};
use urzua_core::report::FailingAs;
use urzua_core::report::{
    census, Failure, Notice, NoticeSeverity, Outcome as Examined, Population, PopulationUnit,
    Report,
};

use super::fix_conflicts::unmerged_refusal;
use crate::checked_write::Writer;
use crate::emit;
use crate::session::{emit_or_not_run, Session};

#[derive(serde::Serialize)]
struct FilenamesReport {
    status: FilenamesStatus,
    apply: bool,
    /// The records the plan read: a run that renames nothing says how many it
    /// looked at, so an empty `renames` is told apart from a run over nothing.
    population: Population,
    renames: Vec<Rename>,
    rewrites: Vec<Citation>,
    unrewritten: Vec<Unrewritten>,
    stale_pins: Vec<StalePin>,
    skipped: Vec<Skipped>,
    /// Every tracked file the run did not search, each with why: a citation in one is
    /// neither rewritten nor listed under `unrewritten`.
    unscanned: Vec<Unscanned>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    results: Vec<WriteResult>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notices: Vec<Notice>,
}

#[derive(Debug, serde::Serialize)]
struct Unscanned {
    file: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<u64>,
    reason: UnscannedReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum UnscannedReason {
    OverLimit,
    Unreadable,
    NotUtf8,
    NotAFile,
}

impl UnscannedReason {
    fn label(self) -> &'static str {
        match self {
            Self::OverLimit => "over-limit",
            Self::Unreadable => "unreadable",
            Self::NotUtf8 => "not-utf8",
            Self::NotAFile => "not-a-file",
        }
    }
}

/// How many files the notice names; the report lists them all.
const NOTICE_FILES: usize = 5;

/// `partial-failure` when any write failed, so the report and the exit code agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum FilenamesStatus {
    Ok,
    PartialFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum Action {
    Rewrite,
    Rename,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum Outcome {
    Applied,
    Skipped,
    Failed,
}

#[derive(serde::Serialize)]
struct WriteResult {
    path: PathBuf,
    action: Action,
    outcome: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl Report for FilenamesReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        let failed = self.results.iter().any(|r| r.outcome == Outcome::Failed);
        ExitCode::from(u8::from(failed))
    }
}

pub fn run(config_path: Option<PathBuf>, apply: bool) -> ExitCode {
    emit_or_not_run(run_inner(config_path, apply))
}

fn run_inner(config_path: Option<PathBuf>, apply: bool) -> Result<ExitCode, Failure> {
    let session = Session::open(config_path)?;
    let (rewritable, report_only, unscanned) = scanned_texts(&session);
    let existing: HashSet<PathBuf> = session
        .discovered
        .paths
        .iter()
        .filter(|p| !session.discovered.staged_deletions.contains(*p))
        .cloned()
        .collect();
    let planned = plan(&PlanInput {
        records: &session.records,
        config: &session.config,
        existing: &existing,
        rewritable: &rewritable,
        report_only: &report_only,
    });
    let population = census(
        PopulationUnit::Record,
        session.records.iter().collect(),
        |_| Examined::Examined,
    );
    let notices = notices_for(&planned, &unscanned, apply);
    let results = if apply && !planned.renames.is_empty() {
        let _lock = urzua_io::FixLock::acquire(&session.repo_root, "migrate filenames --apply")
            .failing(urzua_core::report::FailureKind::Environment)?;
        let root = &session.repo_root;
        let writer = Writer::unattested(root, session.config.authority.as_ref());
        gated_plan(root, writer, &planned, &rewritable)
            .unwrap_or_else(|| write_plan(root, writer, &planned, &rewritable))
    } else {
        Vec::new()
    };
    let failed = results.iter().any(|r| r.outcome == Outcome::Failed);
    let FilenamePlan {
        renames,
        skipped,
        rewrites,
        unrewritten,
        stale_pins,
        ..
    } = planned;
    Ok(emit(&FilenamesReport {
        status: if failed {
            FilenamesStatus::PartialFailure
        } else {
            FilenamesStatus::Ok
        },
        apply,
        population,
        renames,
        rewrites,
        unrewritten,
        stale_pins,
        skipped,
        unscanned,
        results,
        notices,
    }))
}

/// The tracked texts to scan for citations: records and other markdown files are
/// rewritten, any other readable text file is only reported. A tracked file that is not
/// read (over `migrate.max_scanned_bytes`, unreadable, not UTF-8, not a regular file)
/// comes back in the third list with its reason; a path no longer on disk is not one.
fn scanned_texts(
    session: &Session,
) -> (
    HashMap<PathBuf, String>,
    HashMap<PathBuf, String>,
    Vec<Unscanned>,
) {
    let mut rewritable = session.full_text.clone();
    let mut report_only = HashMap::new();
    let mut unscanned = Vec::new();
    for path in &session.discovered.paths {
        if rewritable.contains_key(path) || session.discovered.staged_deletions.contains(path) {
            continue;
        }
        let full = session.repo_root.join(path);
        let skipped = |size, reason| Unscanned {
            file: path.clone(),
            size,
            reason,
        };
        let meta = match std::fs::symlink_metadata(&full) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => {
                unscanned.push(skipped(None, UnscannedReason::Unreadable));
                continue;
            }
        };
        if !meta.file_type().is_file() {
            unscanned.push(skipped(None, UnscannedReason::NotAFile));
            continue;
        }
        let size = Some(meta.len());
        if meta.len() > session.config.migrate.max_scanned_bytes {
            unscanned.push(skipped(size, UnscannedReason::OverLimit));
            continue;
        }
        let text = match urzua_io::read_to_string(&full) {
            Ok(text) => text,
            Err(e) => {
                let reason = if e.kind() == std::io::ErrorKind::InvalidData {
                    UnscannedReason::NotUtf8
                } else {
                    UnscannedReason::Unreadable
                };
                unscanned.push(skipped(size, reason));
                continue;
            }
        };
        let markdown = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if markdown {
            rewritable.insert(path.clone(), text);
        } else {
            report_only.insert(path.clone(), text);
        }
    }
    unscanned.sort_by(|a, b| a.file.cmp(&b.file));
    (rewritable, report_only, unscanned)
}

fn notices_for(planned: &FilenamePlan, unscanned: &[Unscanned], apply: bool) -> Vec<Notice> {
    let mut notices = pin_notice(planned, apply);
    notices.extend(stable_id_notice(planned));
    notices.extend(unscanned_notice(planned, unscanned, apply));
    notices
}

/// A file the run did not read may cite a record it renames. That is not a floor (the
/// bound only limits which files a person-run command searches), so the run goes on, and
/// says what it did not read.
fn unscanned_notice(planned: &FilenamePlan, unscanned: &[Unscanned], apply: bool) -> Vec<Notice> {
    if unscanned.is_empty() {
        return Vec::new();
    }
    let mut files = unscanned
        .iter()
        .take(NOTICE_FILES)
        .map(|u| match u.size {
            Some(size) => format!("{} ({}, {size} bytes)", u.file.display(), u.reason.label()),
            None => format!("{} ({})", u.file.display(), u.reason.label()),
        })
        .collect::<Vec<_>>()
        .join(", ");
    if unscanned.len() > NOTICE_FILES {
        files.push_str(&format!(", and {} more", unscanned.len() - NOTICE_FILES));
    }
    let consequence = match (apply, planned.renames.is_empty()) {
        (true, false) => "the renamed records may still be cited from them, and those citations now dangle",
        (false, false) => "the records this run would rename may be cited from them, and those citations would dangle",
        (_, true) => "a record renamed later may be cited from them",
    };
    let raise = if unscanned
        .iter()
        .any(|u| u.reason == UnscannedReason::OverLimit)
    {
        "; raise `migrate.max_scanned_bytes` to read the files over it"
    } else {
        ""
    };
    vec![Notice {
        severity: NoticeSeverity::Warning,
        subject: "unscanned".to_string(),
        message: format!(
            "{} tracked file(s) were not read for citations (see `unscanned`); {consequence}{raise}: {files}",
            unscanned.len()
        ),
        detail: None,
    }]
}

/// Rewriting a pinned file's text changes its hash. The tool does not re-pin: a re-pin
/// carries a reason a person attests, so it names the command instead.
fn pin_notice(planned: &FilenamePlan, apply: bool) -> Vec<Notice> {
    if planned.stale_pins.is_empty() {
        return Vec::new();
    }
    let verb = if apply { "are stale" } else { "will be stale" };
    vec![Notice {
        severity: NoticeSeverity::Warning,
        subject: "stale-pins".to_string(),
        message: format!(
            "{} evidence pin(s) {verb}: they name a file whose text this run rewrites (see `stale_pins`); run `urzua fix --rebaseline` to list them and re-pin each with a reason you attest",
            planned.stale_pins.len()
        ),
        detail: None,
    }]
}

fn stable_id_notice(planned: &FilenamePlan) -> Vec<Notice> {
    let unpaired: Vec<String> = planned
        .renames
        .iter()
        .filter(|r| !r.has_stable_id)
        .map(|r| r.from.display().to_string())
        .collect();
    if unpaired.is_empty() {
        return Vec::new();
    }
    vec![Notice {
        severity: NoticeSeverity::Warning,
        subject: "stable-id-missing".to_string(),
        message: format!(
            "{} record(s) to rename have no Stable-Id, so a diff cannot pair the rename with the old file; run `urzua migrate ids --apply` first: {}",
            unpaired.len(),
            unpaired.join(", ")
        ),
        detail: None,
    }]
}

/// Rewrites citations first, then renames, so a failure never leaves a renamed file
/// with its citations still pointing at the old name: a failed rewrite stops the
/// renames. A rename that fails after the rewrites leaves citations naming the new
/// path of a file still at its old one; each is reported `failed`, and a rerun renames
/// it (its citations already read the new name), which heals the corpus.
fn write_plan(
    root: &Path,
    writer: Writer<'_>,
    planned: &FilenamePlan,
    originals: &HashMap<PathBuf, String>,
) -> Vec<WriteResult> {
    let mut results = Vec::new();
    for (path, text) in &planned.new_texts {
        results.push(rewrite_one(
            &root.join(path),
            writer,
            path,
            text,
            originals.get(path),
        ));
    }
    // Citations reach the disk before the renames they name, so a power cut
    // cannot keep a rename and lose them. A failure is in the report at the end,
    // also when the last sync of that folder succeeds.
    urzua_io::sync_folders();
    let blocked = results.iter().any(|r| r.outcome == Outcome::Failed);
    for rename in &planned.renames {
        results.push(if blocked {
            WriteResult {
                path: rename.from.clone(),
                action: Action::Rename,
                outcome: Outcome::Skipped,
                error: Some("not renamed: a citation rewrite failed; run again".to_string()),
            }
        } else {
            rename_one(writer, rename)
        });
    }
    results
}

/// The plan's results when a file it would write or rename is unmerged or may not be written:
/// each such file `failed` with the refusal and nothing written, so a migration
/// never lands half done. `None` when none is.
fn gated_plan(
    repo_root: &Path,
    writer: Writer<'_>,
    planned: &FilenamePlan,
    texts: &HashMap<PathBuf, String>,
) -> Option<Vec<WriteResult>> {
    let refuse = |p: &Path| {
        texts
            .get(p)
            .and_then(|text| unmerged_refusal(repo_root, p, text))
    };
    let mut results = Vec::new();
    for (path, text) in &planned.new_texts {
        let judged = || writer.check(path).and_then(|target| target.judge(text));
        let why = refuse(path).or_else(|| judged().err());
        results.extend(why.map(|e| result(path, Action::Rewrite, Err(e))));
    }
    for rename in &planned.renames {
        let (from, to) = (&rename.from, &rename.to);
        let judged = || writer.check_entry(from)?.judge(&writer.check_entry(to)?);
        let why = refuse(from).or_else(|| refuse(to));
        let why = why.or_else(|| judged().err());
        results.extend(why.map(|e| result(&rename.from, Action::Rename, Err(e))));
    }
    (!results.is_empty()).then_some(results)
}

fn result(path: &Path, action: Action, outcome: Result<(), String>) -> WriteResult {
    WriteResult {
        path: path.to_path_buf(),
        action,
        outcome: if outcome.is_ok() {
            Outcome::Applied
        } else {
            Outcome::Failed
        },
        error: outcome.err(),
    }
}

/// Writes the new text only if the file is still what was read, as `fix` does.
fn rewrite_one(
    full: &Path,
    writer: Writer<'_>,
    path: &Path,
    text: &str,
    original: Option<&String>,
) -> WriteResult {
    let outcome = (|| {
        match (urzua_io::read_to_string(full), original) {
            (Ok(on_disk), Some(read)) if on_disk == *read => {}
            (Ok(_), _) => {
                return Err(
                    "the file changed since it was read; nothing was written -- run again"
                        .to_string(),
                )
            }
            (Err(e), _) => return Err(format!("could not re-read: {e}")),
        }
        let target = writer.check(path)?;
        target.replace(text).map_err(|e| e.to_string())
    })();
    result(path, Action::Rewrite, outcome)
}

fn rename_one(writer: Writer<'_>, rename: &Rename) -> WriteResult {
    let outcome = (|| {
        let (from, to) = (
            writer.check_entry(&rename.from)?,
            writer.check_entry(&rename.to)?,
        );
        from.rename_to(&to).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                format!("{} appeared; nothing is overwritten", rename.to.display())
            } else {
                e.to_string()
            }
        })
    })();
    result(&rename.from, Action::Rename, outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_that_fails_after_the_rewrites_is_reported_and_leaves_the_rewrites() {
        let root = std::env::temp_dir().join(format!("urzua-mf-unit-{}", std::process::id()));
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/cites.md"), "see 0001-a.md\n").unwrap();
        let mut planned = FilenamePlan::default();
        planned.new_texts.insert(
            PathBuf::from("docs/cites.md"),
            "see ADR-0001-a.md\n".to_string(),
        );
        // The file to rename is not there, so the rename itself fails.
        planned.renames.push(Rename {
            record_type: "adr".to_string(),
            from: PathBuf::from("docs/0001-a.md"),
            to: PathBuf::from("docs/ADR-0001-a.md"),
            has_stable_id: true,
            id: ("ADR".to_string(), 1),
        });
        let originals = HashMap::from([(
            PathBuf::from("docs/cites.md"),
            "see 0001-a.md\n".to_string(),
        )]);
        let results = write_plan(&root, Writer::unattested(&root, None), &planned, &originals);
        let text = std::fs::read_to_string(root.join("docs/cites.md")).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].outcome, Outcome::Applied);
        assert_eq!(results[1].action, Action::Rename);
        assert_eq!(results[1].outcome, Outcome::Failed);
        assert!(results[1].error.is_some());
        assert_eq!(
            text, "see ADR-0001-a.md\n",
            "the rewrite stays; a rerun renames"
        );
    }
}
