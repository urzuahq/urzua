//! `urzua supersede <OLD> --with <NEW>` (`ADR-117` part 2): what a supersession
//! still lacks, listed or, with `--apply`, written on both records or neither.
//! What is missing and what is refused are `urzua_core::supersede`'s; the
//! identity, the reason, the lock and the gates are the ones `fix` and
//! `reverify` apply under.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::config::Config;
use urzua_core::conflicts::resolve_action;
use urzua_core::fix::{Attestation, RecordForm};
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
    match execute(config_path, &args) {
        Ok(report) => emit(&report),
        Err(e) => emit(&CouldNotRun::from_failure(e)),
    }
}

fn execute(config_path: Option<PathBuf>, args: &SupersedeArgs) -> Result<SupersedeReport, Failure> {
    let reason = validate_reason(
        args.apply,
        args.reason.as_deref(),
        &format!("urzua supersede --apply: pass --reason {SUPERSEDE_REASON}; one record replacing another is a decision, never a computation"),
    )
    .map_err(usage_of)?;
    let workspace = Workspace::open(&[], config_path)?;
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
    let old = named(&session, &args.old)?;
    let new = named(&session, &args.new)?;
    for record in [old, new] {
        refuse_unmerged(&session, record)?;
    }
    let plan = plan_in(&session.config, &session.records, old, new)?;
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
                };
                let (failed, unlogged) = write.apply(&plan, old, new)?;
                report.failed = failed;
                report.notices.extend(unlogged);
                report.status = if report.failed.is_empty() {
                    FixStatus::Applied
                } else {
                    FixStatus::PartialFailure
                };
            }
            None => {
                let gate = supersede::gate_refusal(&session.config, &plan, None);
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

/// `--apply`: both records' new text is computed and read back before either is
/// written.
struct Applying<'a> {
    session: &'a Session,
    attestation: &'a Attestation,
    reason: &'a str,
}

/// One record's file with its text before and after.
struct Change {
    record: PathBuf,
    before: String,
    after: String,
}

impl Applying<'_> {
    /// The records that could not be put back, and the notice naming the ones
    /// written with no revision row.
    fn apply(
        &self,
        plan: &Plan,
        old: &Record,
        new: &Record,
    ) -> Result<(Vec<FixFailure>, Option<Notice>), Failure> {
        let config = &self.session.config;
        if let Some(why) = supersede::gate_refusal(config, plan, Some(self.attestation)) {
            return Err(refuse_usage(format!("{why}; neither record is changed")));
        }
        let mut changes = Vec::new();
        let mut unlogged = std::collections::BTreeSet::new();
        for write in &plan.writes {
            let before = read_for_edit(&self.session.repo_root, &write.record)
                .map_err(|e| refuse_environment(format!("{}: {e}", write.record.display())))?;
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
        let root = &self.session.repo_root;
        let failed = write_all_or_none(&changes, &|record: &Path, text: &str| {
            urzua_io::write_atomic_in(root, &root.join(record), text)
        })?;
        Ok((failed, unlogged_notice(&unlogged)))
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

/// Writes every change, or puts back the ones written when a later one fails.
/// A change that cannot be put back is returned as a failure naming it.
fn write_all_or_none(
    changes: &[Change],
    write: &dyn Fn(&Path, &str) -> std::io::Result<()>,
) -> Result<Vec<FixFailure>, Failure> {
    for (at, change) in changes.iter().enumerate() {
        let Err(why) = write(&change.record, &change.after) else {
            continue;
        };
        let why = format!("could not write {}: {why}", change.record.display());
        let stuck: Vec<FixFailure> = changes[..at]
            .iter()
            .filter_map(|c| {
                let e = write(&c.record, &c.before).err()?;
                Some(FixFailure {
                    record: c.record.clone(),
                    error: format!(
                        "this record is written and could not be put back ({e}), though {why}: run the command again once both files can be written, or restore this one with git"
                    ),
                })
            })
            .collect();
        return if stuck.is_empty() {
            Err(Failure::of(
                FailureKind::Environment,
                format!("{why}; neither record is changed"),
            ))
        } else {
            Ok(stuck)
        };
    }
    Ok(Vec::new())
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

    /// Two records and a disk on which the writes numbered in `fail` fail.
    fn written(fail: &[usize]) -> (Result<Vec<FixFailure>, Failure>, BTreeMap<PathBuf, String>) {
        let changes = [change("new"), change("old")];
        let disk: RefCell<BTreeMap<PathBuf, String>> = RefCell::new(
            changes
                .iter()
                .map(|c| (c.record.clone(), c.before.clone()))
                .collect(),
        );
        let n = RefCell::new(0);
        let result = write_all_or_none(&changes, &|record, text| {
            *n.borrow_mut() += 1;
            if fail.contains(&n.borrow()) {
                return Err(std::io::Error::other("full"));
            }
            disk.borrow_mut().insert(record.into(), text.into());
            Ok(())
        });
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
        assert!(stuck[0].error.contains("could not write old"), "{stuck:?}");
        assert_eq!(disk[Path::new("new")], "new after");
    }
}
