//! `urzua supersede <OLD> --with <NEW>` (`ADR-117` part 2): what a supersession
//! still lacks, listed or, with `--apply`, written on both records or neither.
//! What is missing and what is refused are `urzua_core::supersede`'s; the
//! identity, the reason, the lock and the gates are the ones `fix` and
//! `reverify` apply under.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::config::Config;
use urzua_core::conflicts::resolve_action;
use urzua_core::fix::{ActorKind, Attestation, IdentitySource, RecordForm};
use urzua_core::placeholders::SUPERSEDE_REASON;
use urzua_core::record::Record;
use urzua_core::report::{
    CouldNotRun, Failure, FailureKind, FixFailure, FixStatus, Notice, NoticeSeverity,
    SupersedeReport, SupersedeSide,
};
use urzua_core::rules::{build_normalized_index, record_id, relation_field_name};
use urzua_core::supersede::{self, Plan};
use urzua_core::supersession::Supersessions;
use urzua_core::values::RecordId;

use super::fix::{
    environment_of, identity_notices, refuse_environment, refuse_usage, repo_relative_ids,
    resolve_attestation, unlogged_notice, usage_of, validate_reason,
};
use super::fix_conflicts::{read_for_edit, unmerged_refusal};
use crate::checked_write::Writer;
use crate::emit;
use crate::session::{Session, Workspace};

const NOTICE_PROPOSAL: &str = "supersede.proposal";
const NOTICE_GATED: &str = "authority";

/// The `urzua supersede` command line.
#[derive(clap::Args)]
pub struct SupersedeArgs {
    /// The record that was replaced: its id, or its repo-relative path.
    old: String,
    /// The record that replaced it: its id, or its repo-relative path.
    #[arg(long = "with", value_name = "NEW")]
    new: String,
    /// Write what is missing. Without it nothing is written.
    #[arg(long, requires = "reason")]
    apply: bool,
    /// Who asked for the replacement, in their words: one line without `|`,
    /// recorded in the revision row of every record written.
    #[arg(long, requires = "apply", value_parser = crate::filled)]
    reason: Option<String>,
    /// The person the revision rows name; defaults to the gh or git identity.
    #[arg(long, requires = "apply", value_parser = crate::filled)]
    by: Option<String>,
    /// Who ran the command: `agent` or `human`. The caller's claim, not proof.
    #[arg(long, value_enum, requires = "apply")]
    actor: Option<crate::ActorArg>,
}

pub fn run(config_path: Option<PathBuf>, args: SupersedeArgs) -> ExitCode {
    match execute(|| Workspace::open(&[], config_path), &args, &|_| {}) {
        Ok(report) => emit(&report),
        Err(e) => emit(&CouldNotRun::from_failure(e)),
    }
}

/// The points of a run between which another program may save a record.
#[cfg_attr(not(test), expect(dead_code, reason = "only a test reads the record"))]
enum Moment<'a> {
    /// The records are read.
    Loaded,
    /// This record is about to be written.
    Writing(&'a Path),
}

/// `beside` runs at each `Moment`; only a test's does anything.
fn execute(
    open: impl FnOnce() -> Result<Workspace, Failure>,
    args: &SupersedeArgs,
    beside: &dyn Fn(Moment),
) -> Result<SupersedeReport, Failure> {
    let reason = validate_reason(
        args.apply,
        args.reason.as_deref(),
        &format!("urzua supersede --apply: pass --reason {SUPERSEDE_REASON}; one record replacing another is a decision, never a computation"),
    )
    .map_err(usage_of)?;
    let workspace = open()?;
    let identity = if args.apply {
        workspace
            .config
            .attestation
            .reason
            .check(&reason)
            .map_err(|e| refuse_usage(format!("urzua supersede --apply: {e}")))?;
        let actor = args.actor.map_or(Default::default(), Into::into);
        Some(
            resolve_attestation(
                args.by.as_deref(),
                actor,
                &workspace.repo_root,
                &workspace.config,
            )
            .map_err(usage_of)?,
        )
    } else {
        None
    };
    // Taken before the records are read, so what is written was planned from
    // the text the lock protects.
    let _lock = match identity {
        Some(_) => Some(
            urzua_io::FixLock::acquire(&workspace.repo_root, "supersede --apply")
                .map_err(environment_of)?,
        ),
        None => None,
    };
    let session = Session::load(workspace, |_, _, _| Ok(()))?.refusing_escaping_records()?;
    beside(Moment::Loaded);
    let old = named(&session, &args.old)?;
    let new = named(&session, &args.new)?;
    for record in [old, new] {
        refuse_unmerged(&session, record)?;
    }
    refuse_one_file(&session.repo_root, old, new)?;
    let mut plan = plan_in(&session.config, &session.records, old, new)?;
    let mut report = SupersedeReport {
        status: FixStatus::Ok,
        mode: if args.apply { "apply" } else { "detect" },
        old: side(&session.config, old),
        new: side(&session.config, new),
        proposal: plan.proposal,
        writes: Vec::new(),
        failed: Vec::new(),
        reason: args.apply.then_some(reason),
        identity: identity.as_ref().map(|i| i.report.clone()),
        notices: identity_notices(identity.as_ref()),
        gated: false,
    };
    report.notices.extend(proposal_notice(&report));
    if !plan.writes.is_empty() {
        match &identity {
            Some(identity) => {
                let reason = report.reason.as_deref().unwrap_or_default();
                let write = Applying {
                    session: &session,
                    attestation: &identity.attestation,
                    reason,
                    beside,
                };
                let (failed, unlogged) = write.apply(&mut plan, old, new)?;
                report.status = if failed.is_empty() {
                    FixStatus::Applied
                } else {
                    FixStatus::PartialFailure
                };
                report.failed = failed;
                report.notices.extend(unlogged_notice(&unlogged));
            }
            None => {
                let gate = gate_ahead(&session, &plan);
                report.gated = gate.is_some();
                report.notices.extend(gate.map(gated_notice));
                report.status = FixStatus::RepairsAvailable;
            }
        }
    }
    report.writes = plan.writes;
    Ok(report)
}

fn refuse_unmerged(session: &Session, record: &Record) -> Result<(), Failure> {
    let Some(text) = session.full_text.get(&record.path) else {
        return Ok(());
    };
    match unmerged_refusal(&session.repo_root, &record.path, text) {
        None => Ok(()),
        Some(why) => Err(Failure::with_next(
            FailureKind::Environment,
            format!(
                "{}: {why}; neither record is changed",
                record.path.display()
            ),
            resolve_action(),
        )),
    }
}

/// Refuses two records that are one file: the second write would replace the
/// first. Hard links pass, since a write renames a fresh file over its own name.
fn refuse_one_file(root: &Path, old: &Record, new: &Record) -> Result<(), Failure> {
    let file = |record: &Record| {
        std::fs::canonicalize(root.join(&record.path)).map_err(|e| {
            refuse_environment(format!(
                "{}: could not resolve: {e}; neither record is changed",
                record.path.display()
            ))
        })
    };
    if old.path == new.path || file(old)? != file(new)? {
        return Ok(());
    }
    Err(refuse_environment(format!(
        "{} and {} are one file, reached through a symbolic link, so one cannot replace the other: give each record a file of its own first; neither record is changed",
        old.path.display(),
        new.path.display()
    )))
}

fn plan_in(
    config: &Config,
    records: &[Record],
    old: &Record,
    new: &Record,
) -> Result<Plan, Failure> {
    let at = |wanted: &Record| {
        records
            .iter()
            .find(|r| r.path == wanted.path)
            .ok_or_else(|| Failure::internal("a planned record is not in the corpus"))
    };
    let index = build_normalized_index(records);
    let links = Supersessions::read(records, config, &index);
    supersede::plan(config, &links, at(old)?, at(new)?)
}

/// The record `arg` names, by its id or its path. An id two records share names
/// neither: the link would resolve to whichever sorts first.
fn named<'a>(session: &'a Session, arg: &str) -> Result<&'a Record, Failure> {
    let has_id = |record: &Record, id: &RecordId| {
        record_id(record).is_some_and(|own| RecordId::new(&own) == *id)
    };
    let path = repo_relative_ids(&session.repo_root, &[arg.to_string()]);
    let by_path = session
        .records
        .iter()
        .find(|r| path.contains(&r.path.display().to_string()));
    let id = match by_path {
        Some(record) => match record_id(record) {
            Some(id) => RecordId::new(&id),
            None => return Ok(record),
        },
        None => RecordId::new(arg),
    };
    let found: Vec<&Record> = session.records.iter().filter(|r| has_id(r, &id)).collect();
    match found[..] {
        [record] => Ok(record),
        [] => Err(refuse_usage(format!(
            "'{arg}' is no record: name one by its id or its repo-relative path (a new record is read once `git add` stages it)"
        ))),
        _ => Err(refuse_usage(format!(
            "more than one record has the id '{arg}' names ({}), so a link to it says nothing: give each its own number first",
            found
                .iter()
                .map(|r| r.path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

fn side(config: &Config, record: &Record) -> SupersedeSide {
    let field = relation_field_name(
        config,
        &record.record_type,
        urzua_core::config::RelationRole::Status,
    );
    SupersedeSide {
        id: record_id(record).unwrap_or_default(),
        record: record.path.clone(),
        status: record.header.get(field).unwrap_or_default().to_string(),
    }
}

fn proposal_notice(report: &SupersedeReport) -> Option<Notice> {
    let (old, new) = (&report.old, &report.new);
    report.proposal.then(|| {
        Notice::new(
            NoticeSeverity::Info,
            NOTICE_PROPOSAL.to_string(),
            format!(
                "{} is '{}', not accepted yet, so only its own link to {} is written and {} stands as it is; run the same command again once {} is accepted, in the commit that accepts it",
                new.id, new.status, old.id, old.id, new.id
            ),
        )
    })
}

fn gated_notice(gate: String) -> Notice {
    Notice::new(NoticeSeverity::Warning, NOTICE_GATED.to_string(), gate)
}

/// Why a gate keeps the plan from being applied by someone who has not said who
/// they are, as the preview tells it.
fn gate_ahead(session: &Session, plan: &Plan) -> Option<String> {
    let config = &session.config;
    let nobody = Attestation::new("", IdentitySource::GitConfig, ActorKind::Unspecified);
    let writer = Writer::attested(&session.repo_root, config.authority.as_ref(), &nobody);
    let refused = |w: &supersede::Write| {
        let target = match writer.check(&w.record) {
            Ok(target) => target,
            Err(why) => return Some(why),
        };
        let before = session.full_text.get(&w.record)?;
        let form = RecordForm::of(config, &w.record_type);
        let after = supersede::apply(before, w, &form, &urzua_io::today(), &nobody, "").ok()?;
        target.judge(&after).err()
    };
    supersede::gate_refusal(config, plan, Some(&nobody))
        .or_else(|| plan.writes.iter().find_map(refused))
}

/// `--apply`: both records' new text is computed and read back before either is
/// written.
struct Applying<'a> {
    session: &'a Session,
    attestation: &'a Attestation,
    reason: &'a str,
    beside: &'a dyn Fn(Moment),
}

/// One record's file with its text before and after.
struct Change {
    record: PathBuf,
    before: String,
    after: String,
}

impl Change {
    /// Whether every line the edit added is in `text`, as often as it was
    /// written: another line of the record may read the same.
    fn stands_in(&self, text: &str) -> bool {
        let count = |text: &str, line: &str| text.lines().filter(|l| *l == line).count();
        self.after.lines().all(|line| {
            let written = count(&self.after, line);
            written <= count(&self.before, line) || written <= count(text, line)
        })
    }
}

impl Applying<'_> {
    /// The records not left as the run meant, and the ones given no revision
    /// row. With any of the first, `plan` keeps only the edits the files hold.
    fn apply(
        &self,
        plan: &mut Plan,
        old: &Record,
        new: &Record,
    ) -> Result<(Vec<FixFailure>, BTreeSet<PathBuf>), Failure> {
        let config = &self.session.config;
        let root = &self.session.repo_root;
        let writer = Writer::attested(root, config.authority.as_ref(), self.attestation);
        let refusal = supersede::gate_refusal(config, plan, Some(self.attestation)).or_else(|| {
            let mut writes = plan.writes.iter();
            writes.find_map(|w| writer.check(&w.record).err())
        });
        if let Some(why) = refusal {
            return Err(refuse_usage(format!("{why}; neither record is changed")));
        }
        for record in [old, new] {
            self.refuse_changed(&record.path)?;
        }
        let mut changes = Vec::new();
        let mut unlogged = BTreeSet::new();
        for write in &plan.writes {
            let before = self.loaded(&write.record).to_string();
            let form = RecordForm::of(config, &write.record_type);
            let after = supersede::apply(
                &before,
                write,
                &form,
                &urzua_io::today(),
                self.attestation,
                self.reason,
            )
            .map_err(|e| {
                refuse_usage(format!(
                    "{}: {e}; neither record is changed",
                    write.record.display()
                ))
            })?;
            if form.takes_no_row(&before) {
                unlogged.insert(write.record.clone());
            }
            changes.push(Change {
                record: write.record.clone(),
                before,
                after,
            });
        }
        self.reads_back(&changes, old, new)?;
        for change in &changes {
            let judged = writer.check(&change.record);
            judged
                .and_then(|target| target.judge(&change.after))
                .map_err(|why| refuse_usage(format!("{why}; neither record is changed")))?;
        }
        let failed = write_all_or_none(
            &changes,
            &Files {
                read: &|record| urzua_io::read_to_string(&root.join(record)),
                write: &|record, text| {
                    (self.beside)(Moment::Writing(record));
                    let refused = |e| std::io::Error::new(std::io::ErrorKind::PermissionDenied, e);
                    writer.check(record).map_err(refused)?.replace(text)
                },
            },
        )?;
        if !failed.is_empty() {
            for write in &mut plan.writes {
                let change = changes.iter().find(|c| c.record == write.record);
                write
                    .edits
                    .retain(|edit| change.is_some_and(|c| self.holds(c, &edit.field)));
            }
            plan.writes.retain(|w| !w.edits.is_empty());
            unlogged.retain(|r| plan.writes.iter().any(|w| w.record == *r));
        }
        Ok((failed, unlogged))
    }

    fn loaded(&self, record: &Path) -> &str {
        let text = self.session.full_text.get(record);
        text.map(String::as_str).unwrap_or_default()
    }

    /// Refuses a record that no longer holds the text the plan was made from.
    fn refuse_changed(&self, record: &Path) -> Result<(), Failure> {
        let text = read_for_edit(&self.session.repo_root, record).map_err(|e| {
            refuse_environment(format!(
                "{}: {e}; neither record is changed by this command",
                record.display()
            ))
        })?;
        if text == self.loaded(record) {
            Ok(())
        } else {
            Err(Unwritten::changed(record).refusal())
        }
    }

    /// Whether the record's file reads `field` as the change wrote it.
    fn holds(&self, change: &Change, field: &str) -> bool {
        let config = &self.session.config;
        let value = |text: &str| {
            let record =
                crate::discovery::parse_prospective_record(config, &change.record, text).ok()?;
            record.header.get(field).map(str::to_string)
        };
        urzua_io::read_to_string(&self.session.repo_root.join(&change.record))
            .is_ok_and(|text| value(&text).is_some() && value(&text) == value(&change.after))
    }

    /// Plans again from the text about to be written: anything still missing is
    /// an edit the record's own YAML reads otherwise.
    fn reads_back(&self, changes: &[Change], old: &Record, new: &Record) -> Result<(), Failure> {
        let config = &self.session.config;
        let mut records = self.session.records.clone();
        for change in changes {
            let parsed =
                crate::discovery::parse_prospective_record(config, &change.record, &change.after)
                    .map_err(environment_of)?;
            for record in records.iter_mut().filter(|r| r.path == change.record) {
                *record = parsed.clone();
            }
        }
        match plan_in(config, &records, old, new) {
            Ok(left) if left.writes.is_empty() => Ok(()),
            _ => Err(refuse_usage(format!(
                "the edit to {} would not read back as written: make its status and link fields plain values first; neither record is changed",
                changes
                    .iter()
                    .map(|c| c.record.display().to_string())
                    .collect::<Vec<_>>()
                    .join(" or ")
            ))),
        }
    }
}

/// The records' files. Other programs do not take the write lock, so each write
/// reads its file first; an edit saved between that read and the write is lost.
struct Files<'a> {
    read: &'a dyn Fn(&Path) -> std::io::Result<String>,
    write: &'a dyn Fn(&Path, &str) -> std::io::Result<()>,
}

/// Why a record is not written, and what to do about it.
struct Unwritten {
    why: String,
    advice: &'static str,
}

impl Unwritten {
    fn changed(record: &Path) -> Self {
        Unwritten {
            why: format!(
                "{} changed after this command read it, so it is not written",
                record.display()
            ),
            advice: ". Run the command again",
        }
    }

    /// The refusal of a run that leaves neither record changed.
    fn refusal(&self) -> Failure {
        refuse_environment(format!(
            "{}; neither record is changed by this command{}",
            self.why, self.advice
        ))
    }
}

const TO_COMPLETE: &str = "then run the command again to write the link or status that is missing; a lost revision row alone is not written again";

impl Files<'_> {
    /// Writes a change over the text it was made from.
    fn write_over(&self, change: &Change) -> Result<(), Unwritten> {
        let record = change.record.display();
        let why = match (self.read)(&change.record) {
            Ok(text) if text == change.before => {
                match (self.write)(&change.record, &change.after) {
                    Ok(()) => return Ok(()),
                    Err(e) => format!("could not write {record}: {e}"),
                }
            }
            Ok(_) => return Err(Unwritten::changed(&change.record)),
            Err(e) => format!("could not read {record} again: {e}"),
        };
        Err(Unwritten { why, advice: "" })
    }

    /// Puts a written change back where the file still holds it, because the
    /// other record is not written; the error says what the file is left as
    /// and what to do.
    fn put_back(&self, change: &Change, other: &Unwritten) -> Result<(), String> {
        let record = change.record.display();
        let state = match (self.read)(&change.record) {
            Ok(text) if text == change.before => return Ok(()),
            Ok(text) if text == change.after => {
                match (self.write)(&change.record, &change.before) {
                    Ok(()) => return Ok(()),
                    Err(e) => format!(
                        "{record} holds this command's edits and could not be put back ({e})"
                    ),
                }
            }
            Ok(_) => format!(
                "{record} changed again after this command wrote it, so it is left as it is, not put back"
            ),
            Err(e) => {
                return Err(format!(
                    "{record} could not be read again after this command wrote it ({e}), so it is not put back. The other record is not written: {}. Restore {record} first, then run the command again once both files can be written",
                    other.why
                ))
            }
        };
        Err(format!(
            "{state}. The other record is not written: {}. Read {record}, then run the command again once both files can be written, or take out by hand any of this command's edits it still holds",
            other.why
        ))
    }

    /// Reads a change again once all are written; the error says what became
    /// of it and what to do.
    fn still_stands(&self, change: &Change) -> Result<(), String> {
        let record = change.record.display();
        match (self.read)(&change.record) {
            Ok(text) if change.stands_in(&text) => Ok(()),
            Ok(_) => Err(format!(
                "{record} changed again after this command wrote it and no longer holds all of its edits. Read it, {TO_COMPLETE}"
            )),
            Err(e) => Err(format!(
                "{record} could not be read again after this command wrote it ({e}). Restore {record} first, {TO_COMPLETE}"
            )),
        }
    }
}

/// The failure of each change `outcome` gives an error for.
fn failures(
    changes: &[Change],
    outcome: impl Fn(&Change) -> Result<(), String>,
) -> Vec<FixFailure> {
    let failed = |c: &Change| {
        Some(FixFailure {
            record: c.record.clone(),
            error: outcome(c).err()?,
        })
    };
    changes.iter().filter_map(failed).collect()
}

/// Writes every change, or puts back the ones written when a later one fails.
/// A change that is not put back, or that another program undid before the last
/// write was made, is returned as a failure naming it.
fn write_all_or_none(changes: &[Change], files: &Files) -> Result<Vec<FixFailure>, Failure> {
    for (at, change) in changes.iter().enumerate() {
        let Err(why) = files.write_over(change) else {
            continue;
        };
        let left = failures(&changes[..at], |c| files.put_back(c, &why));
        return if left.is_empty() {
            Err(why.refusal())
        } else {
            Ok(left)
        };
    }
    Ok(failures(changes, |c| files.still_stands(c)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    fn change(name: &str) -> Change {
        Change {
            record: name.into(),
            before: format!("{name} before"),
            after: format!("{name} after"),
        }
    }

    type Disk = BTreeMap<PathBuf, String>;

    /// Two records and a disk on which the writes numbered in `fail` fail.
    fn written(fail: &[usize]) -> (Result<Vec<FixFailure>, Failure>, Disk) {
        written_beside(fail, &|_, _| {})
    }

    /// The same, with another program that is given the disk after each write.
    fn written_beside(
        fail: &[usize],
        other: &dyn Fn(usize, &mut Disk),
    ) -> (Result<Vec<FixFailure>, Failure>, Disk) {
        let changes = [change("new"), change("old")];
        let disk: RefCell<Disk> = RefCell::new(
            changes
                .iter()
                .map(|c| (c.record.clone(), c.before.clone()))
                .collect(),
        );
        other(0, &mut disk.borrow_mut());
        let n = RefCell::new(0);
        let write = |record: &Path, text: &str| {
            *n.borrow_mut() += 1;
            if fail.contains(&n.borrow()) {
                return Err(std::io::Error::other("full"));
            }
            disk.borrow_mut().insert(record.into(), text.into());
            other(*n.borrow(), &mut disk.borrow_mut());
            Ok(())
        };
        let read = |record: &Path| {
            let gone = || std::io::Error::from(std::io::ErrorKind::NotFound);
            disk.borrow().get(record).cloned().ok_or_else(gone)
        };
        let result = write_all_or_none(
            &changes,
            &Files {
                read: &read,
                write: &write,
            },
        );
        (result, disk.into_inner())
    }

    #[test]
    fn a_failed_second_write_puts_the_first_back() {
        let (result, disk) = written(&[]);
        assert!(result.unwrap().is_empty());
        assert_eq!(disk[Path::new("old")], "old after");
        for fail in [1, 2] {
            let (result, disk) = written(&[fail]);
            assert!(result
                .unwrap_err()
                .message
                .contains("neither record is changed"));
            assert_eq!(disk[Path::new("new")], "new before");
            assert_eq!(disk[Path::new("old")], "old before");
        }
    }

    #[test]
    fn a_first_write_that_cannot_be_put_back_is_named() {
        let (result, disk) = written(&[2, 3]);
        let stuck = result.unwrap();
        assert_eq!(stuck.len(), 1);
        assert_eq!(stuck[0].record, Path::new("new"));
        for says in [
            "could not write old",
            "new holds this command's edits and could not be put back (full)",
            "take out by hand",
        ] {
            assert!(stuck[0].error.contains(says), "{says}: {stuck:?}");
        }
        assert_eq!(disk[Path::new("new")], "new after");
    }

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const OLD: &str = "docs/adr/ADR-1-old.md";
    const NEW: &str = "docs/adr/ADR-2-new.md";
    const BEFORE: &str = "---\nStatus: Accepted\n---\n# T\n";
    const NEW_AFTER: &str = "---\nStatus: Accepted\nSwap: ADR-1\n---\n# T\n";

    /// What a run over real files left, with `beside` given the repository root.
    struct Raced {
        result: Result<SupersedeReport, Failure>,
        /// OLD and NEW as the run left them; empty where one cannot be read.
        old: String,
        new: String,
    }

    impl Raced {
        /// The run's one failure's message, and the records `writes` lists.
        fn partial(self) -> (String, Vec<PathBuf>) {
            let report = self.result.unwrap();
            assert_eq!(report.status, FixStatus::PartialFailure);
            let failed: Vec<_> = report.failed.iter().map(|f| f.record.as_path()).collect();
            assert_eq!(failed, [Path::new(NEW)]);
            let writes: Vec<_> = report.writes.iter().map(|w| w.record.clone()).collect();
            let unlogged: Vec<_> = report
                .notices
                .iter()
                .filter(|n| n.subject == urzua_core::report::NOTICE_LOG_ABSENT)
                .collect();
            for record in [OLD, NEW] {
                assert_eq!(
                    unlogged.iter().any(|n| n.message.contains(record)),
                    writes.iter().any(|w| w == Path::new(record)),
                    "{record}: {unlogged:?}"
                );
            }
            (report.failed[0].error.clone(), writes)
        }
    }

    fn raced(name: &str, beside: &dyn Fn(&Path, Moment)) -> Raced {
        raced_from(name, BEFORE, beside)
    }

    /// The same, with the text NEW has before the run.
    fn raced_from(name: &str, new: &str, beside: &dyn Fn(&Path, Moment)) -> Raced {
        let dir = Scratch(std::env::temp_dir().join(format!(
            "urzua-supersede-race-{name}-{}",
            std::process::id()
        )));
        let _ = std::fs::remove_dir_all(&dir.0);
        std::fs::create_dir_all(dir.0.join("docs/adr")).unwrap();
        std::fs::create_dir_all(dir.0.join(".urzua")).unwrap();
        let root = dir.0.canonicalize().unwrap();
        let config_path = root.join(".urzua/config.yaml");
        std::fs::write(
            &config_path,
            "schema_version: 2\nrules: {relation.supersession-reciprocity: error}\nrecord_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Status]\n    known_fields: [Swap]\n    relation_fields: {supersession: Swap}\n    revision_log: {required: false}\n    statuses: {values: [Proposed, Accepted, Superseded], success: [Accepted], failure: [Superseded], superseded: Superseded, initial: [Proposed], transitions: {Proposed: [Accepted], Accepted: [Superseded]}}\n",
        )
        .unwrap();
        std::fs::write(root.join(OLD), BEFORE).unwrap();
        std::fs::write(root.join(NEW), new).unwrap();
        for args in [&["init", "-q"][..], &["add", "-A"]] {
            let mut git = std::process::Command::new("git");
            assert!(git
                .args(args)
                .current_dir(&root)
                .status()
                .unwrap()
                .success());
        }
        let args = SupersedeArgs {
            old: "ADR-1".into(),
            new: "ADR-2".into(),
            apply: true,
            reason: Some("the maintainer asked for it".into()),
            by: Some("ana".into()),
            actor: Some(crate::ActorArg::Agent),
        };
        let open = || {
            Ok(Workspace {
                repo_root: root.clone(),
                config: crate::discovery::load_config(&config_path)?,
                config_path: config_path.clone(),
            })
        };
        let result = execute(open, &args, &|moment| beside(&root, moment));
        let text = |record| std::fs::read_to_string(root.join(record)).unwrap_or_default();
        Raced {
            result,
            old: text(OLD),
            new: text(NEW),
        }
    }

    /// Runs `theirs` between the two writes.
    fn between(theirs: impl Fn(&Path)) -> impl Fn(&Path, Moment) {
        move |root, moment| {
            if matches!(moment, Moment::Writing(record) if record == Path::new(OLD)) {
                theirs(root);
            }
        }
    }

    #[cfg(unix)]
    fn make_read_only(path: PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o444)).unwrap();
    }

    /// Another program saves NEW while OLD is about to be written, and OLD
    /// cannot be.
    #[cfg(unix)]
    #[test]
    fn a_save_between_the_two_writes_is_kept_and_the_report_says_what_is_left() {
        let theirs = format!("{NEW_AFTER}\nA paragraph saved by an editor.\n");
        let run = raced(
            "kept",
            &between(|root| {
                std::fs::write(root.join(NEW), &theirs).unwrap();
                make_read_only(root.join(OLD));
            }),
        );
        assert_eq!((run.old.as_str(), &run.new), (BEFORE, &theirs));
        let (message, writes) = run.partial();
        assert_eq!(message, format!(
            "{NEW} changed again after this command wrote it, so it is left as it is, not put back. The other record is not written: could not write {OLD}: the file is read-only. Read {NEW}, then run the command again once both files can be written, or take out by hand any of this command's edits it still holds"
        ));
        assert_eq!(writes, [PathBuf::from(NEW)]);
    }

    /// An editor saves the text it opened before the run over NEW, and OLD is
    /// written: `applied` would claim an edit that no file holds.
    #[test]
    fn a_stale_save_over_a_written_record_is_not_reported_applied() {
        let run = raced(
            "stale",
            &between(|root| std::fs::write(root.join(NEW), BEFORE).unwrap()),
        );
        assert_eq!(run.new, BEFORE);
        assert!(run.old.contains("Status: Superseded\nSwap: ADR-2\n"));
        let (message, writes) = run.partial();
        assert_eq!(message, format!(
            "{NEW} changed again after this command wrote it and no longer holds all of its edits. Read it, then run the command again to write the link or status that is missing; a lost revision row alone is not written again"
        ));
        assert_eq!(writes, [PathBuf::from(OLD)]);
    }

    /// A save that keeps the edits leaves the report true.
    #[test]
    fn a_save_that_keeps_the_edits_is_still_applied() {
        let theirs = format!("{NEW_AFTER}\nMore.\n");
        let run = raced(
            "added",
            &between(|root| std::fs::write(root.join(NEW), &theirs).unwrap()),
        );
        assert_eq!(run.new, theirs);
        assert_eq!(run.result.unwrap().status, FixStatus::Applied);
    }

    /// Either record saved between the load, which the plan is made from, and
    /// the read its edit is made in.
    #[test]
    fn a_save_after_the_load_is_refused_before_a_write() {
        let theirs = BEFORE.replace("Accepted", "Proposed");
        for (name, record) in [("load-new", NEW), ("load-old", OLD)] {
            let run = raced(name, &|root, moment| {
                if matches!(moment, Moment::Loaded) {
                    std::fs::write(root.join(record), &theirs).unwrap();
                }
            });
            let (old, new) = match record {
                NEW => (BEFORE, theirs.as_str()),
                _ => (theirs.as_str(), BEFORE),
            };
            assert_eq!((run.old.as_str(), run.new.as_str()), (old, new));
            assert_eq!(run.result.unwrap_err().message, format!(
                "{record} changed after this command read it, so it is not written; neither record is changed by this command. Run the command again"
            ));
        }
    }

    /// NEW has its link, so only OLD is to be written and no write reads NEW
    /// again: OLD would be replaced by a record that is a proposal once more.
    #[test]
    fn a_new_record_that_needs_no_edit_is_refused_too_when_saved_after_the_load() {
        let theirs = NEW_AFTER.replace("Accepted", "Proposed");
        let run = raced_from("linked", NEW_AFTER, &|root, moment| {
            if matches!(moment, Moment::Loaded) {
                std::fs::write(root.join(NEW), &theirs).unwrap();
            }
        });
        assert_eq!((run.old.as_str(), &run.new), (BEFORE, &theirs));
        assert_eq!(run.result.unwrap_err().message, format!(
            "{NEW} changed after this command read it, so it is not written; neither record is changed by this command. Run the command again"
        ));
    }

    /// NEW can no longer be read after its write: the advice is to restore it,
    /// and `writes` claims nothing of it.
    #[cfg(unix)]
    #[test]
    fn a_record_that_cannot_be_read_again_is_to_be_restored_first() {
        type Spoil = fn(PathBuf);
        let spoils: [(&str, Spoil); 3] = [
            ("gone", |p| std::fs::remove_file(p).unwrap()),
            ("folder", |p| {
                std::fs::remove_file(&p).unwrap();
                std::fs::create_dir(p).unwrap();
            }),
            ("bytes", |p| std::fs::write(p, [0xff, 0xfe]).unwrap()),
        ];
        for (name, spoil) in spoils {
            let run = raced(
                &format!("{name}-refused"),
                &between(|root| {
                    spoil(root.join(NEW));
                    make_read_only(root.join(OLD));
                }),
            );
            let (message, writes) = run.partial();
            let unread = format!("{NEW} could not be read again after this command wrote it (");
            assert!(message.starts_with(&unread), "{message}");
            assert!(
                message.ends_with(&format!(
                    "could not write {OLD}: the file is read-only. Restore {NEW} first, then run the command again once both files can be written"
                )),
                "{message}"
            );
            assert!(writes.is_empty(), "{name}: {writes:?}");

            let run = raced(
                &format!("{name}-written"),
                &between(|root| spoil(root.join(NEW))),
            );
            let (message, writes) = run.partial();
            assert!(message.starts_with(&unread), "{message}");
            assert!(
                message.ends_with(&format!(
                    "Restore {NEW} first, then run the command again to write the link or status that is missing; a lost revision row alone is not written again"
                )),
                "{message}"
            );
            assert_eq!(writes, [PathBuf::from(OLD)], "{name}");
        }
    }

    #[test]
    fn the_command_is_to_be_run_again_only_once() {
        for (when, theirs) in [(0, "old"), (1, "new")] {
            let (result, _) = written_beside(&[3], &|n, disk| {
                if n == when {
                    disk.insert(theirs.into(), "theirs".into());
                }
                if n == 1 {
                    disk.insert("old".into(), "theirs".into());
                }
            });
            let error = match result {
                Ok(left) => left[0].error.clone(),
                Err(e) => e.message,
            };
            let times = error
                .to_lowercase()
                .matches("run the command again")
                .count();
            assert_eq!(times, 1, "{error}");
        }
    }

    #[test]
    fn a_lost_line_is_seen_though_the_text_has_its_like_elsewhere() {
        let change = Change {
            record: "new".into(),
            before: "a: x\n\na: 1\n".into(),
            after: "a: 1\n\na: 1\nrow\n".into(),
        };
        assert!(change.stands_in("a: 1\n\na: 1\nrow\nmore\n"));
        assert!(!change.stands_in("a: x\n\na: 1\nrow\n"));
        assert!(!change.stands_in("a: 1\n\na: 1\n"));
    }

    #[test]
    fn an_edit_saved_after_the_first_write_is_not_undone() {
        let (result, disk) = written_beside(&[2], &|n, disk| {
            if n == 1 {
                disk.insert("new".into(), "new after, and theirs".into());
            }
        });
        assert_eq!(disk[Path::new("new")], "new after, and theirs");
        assert_eq!(disk[Path::new("old")], "old before");
        let left = result.unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].record, Path::new("new"));
        for says in [
            "new changed again after this command wrote it",
            "could not write old: full",
            "run the command again",
        ] {
            assert!(left[0].error.contains(says), "{says}: {left:?}");
        }
    }

    #[test]
    fn a_record_that_is_gone_after_its_write_is_not_made_again() {
        let (result, disk) = written_beside(&[2], &|n, disk| {
            if n == 1 {
                disk.remove(Path::new("new"));
            }
        });
        assert!(!disk.contains_key(Path::new("new")));
        assert!(result.unwrap()[0].error.contains("could not be read again"));
    }

    #[test]
    fn an_edit_saved_before_a_write_is_kept_and_refuses_both() {
        for (when, theirs) in [(0, "new"), (0, "old"), (1, "old")] {
            let (result, disk) = written_beside(&[], &|n, disk| {
                if n == when {
                    disk.insert(theirs.into(), "theirs".into());
                }
            });
            let error = result.unwrap_err().message;
            for says in [
                format!("{theirs} changed after this command read it"),
                "neither record is changed by this command".into(),
            ] {
                assert!(error.contains(&says), "{when} {theirs}: {error}");
            }
            for record in ["new", "old"] {
                let kept = if record == theirs {
                    "theirs".to_string()
                } else {
                    format!("{record} before")
                };
                assert_eq!(disk[Path::new(record)], kept, "{when} {theirs}");
            }
        }
    }
}
