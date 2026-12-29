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
    match execute(|| Workspace::open(&[], config_path), &args, &|_| {}) {
        Ok(report) => emit(&report),
        Err(e) => emit(&CouldNotRun::from_failure(e)),
    }
}

/// `before_write` runs with each record about to be written; only a test's does
/// anything.
fn execute(
    open: impl FnOnce() -> Result<Workspace, Failure>,
    args: &SupersedeArgs,
    before_write: &dyn Fn(&Path),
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
        Some(_) => Some(urzua_io::FixLock::acquire(&workspace.repo_root).map_err(environment_of)?),
        None => None,
    };
    let session = Session::load(workspace, |_, _, _| Ok(()))?.refusing_escaping_records()?;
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
                    before_write,
                };
                let (failed, mut unlogged) = write.apply(&plan, old, new)?;
                report.status = if failed.is_empty() {
                    FixStatus::Applied
                } else {
                    let left = |record: &Path| failed.iter().any(|f| f.record == record);
                    plan.writes.retain(|w| left(&w.record));
                    unlogged.retain(|r| left(r));
                    FixStatus::PartialFailure
                };
                report.failed = failed;
                report.notices.extend(unlogged_notice(&unlogged));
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

/// `--apply`: both records' new text is computed and read back before either is
/// written.
struct Applying<'a> {
    session: &'a Session,
    attestation: &'a Attestation,
    reason: &'a str,
    before_write: &'a dyn Fn(&Path),
}

/// One record's file with its text before and after.
struct Change {
    record: PathBuf,
    before: String,
    after: String,
}

impl Applying<'_> {
    /// The records left changed though not every write landed, and the ones
    /// given no revision row.
    fn apply(
        &self,
        plan: &Plan,
        old: &Record,
        new: &Record,
    ) -> Result<(Vec<FixFailure>, BTreeSet<PathBuf>), Failure> {
        let config = &self.session.config;
        if let Some(why) = supersede::gate_refusal(config, plan, Some(self.attestation)) {
            return Err(refuse_usage(format!("{why}; neither record is changed")));
        }
        let mut changes = Vec::new();
        let mut unlogged = BTreeSet::new();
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
        let failed = write_all_or_none(
            &changes,
            &Files {
                read: &|record| urzua_io::read_to_string(&root.join(record)),
                write: &|record, text| {
                    (self.before_write)(record);
                    urzua_io::write_atomic_in(root, &root.join(record), text)
                },
            },
        )?;
        Ok((failed, unlogged))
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

impl Files<'_> {
    /// Writes a change over the text it was made from; the error says why not.
    fn write_over(&self, change: &Change) -> Result<(), String> {
        let record = change.record.display();
        match (self.read)(&change.record) {
            Ok(text) if text == change.before => (self.write)(&change.record, &change.after)
                .map_err(|e| format!("could not write {record}: {e}")),
            Ok(_) => Err(format!(
                "{record} changed after this command read it, so it is not written: run the command again"
            )),
            Err(e) => Err(format!("could not read {record} again: {e}")),
        }
    }

    /// Puts a written change back where the file still holds it; the error says
    /// what the file is left as.
    fn put_back(&self, change: &Change) -> Result<(), String> {
        let record = change.record.display();
        match (self.read)(&change.record) {
            Ok(text) if text == change.before => Ok(()),
            Ok(text) if text == change.after => (self.write)(&change.record, &change.before)
                .map_err(|e| {
                    format!("{record} holds this command's edits and could not be put back ({e})")
                }),
            Ok(_) => Err(format!(
                "{record} changed again after this command wrote it, so it is left as it is, not put back"
            )),
            Err(e) => Err(format!(
                "{record} could not be read again after this command wrote it ({e}), so it is left as it is, not put back"
            )),
        }
    }
}

/// Writes every change, or puts back the ones written when a later one fails.
/// A change that is not put back is returned as a failure naming it.
fn write_all_or_none(changes: &[Change], files: &Files) -> Result<Vec<FixFailure>, Failure> {
    for (at, change) in changes.iter().enumerate() {
        let Err(why) = files.write_over(change) else {
            continue;
        };
        let left: Vec<FixFailure> = changes[..at]
            .iter()
            .filter_map(|c| {
                let state = files.put_back(c).err()?;
                Some(FixFailure {
                    record: c.record.clone(),
                    error: format!(
                        "{state}. The other record is not written: {why}. Read this one, then run the command again once both files can be written, or take out by hand the edits `writes` lists and their revision row"
                    ),
                })
            })
            .collect();
        return if left.is_empty() {
            Err(refuse_environment(format!(
                "{why}; neither record is changed by this command"
            )))
        } else {
            Ok(left)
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

    /// The whole command over real files: another program saves NEW while OLD
    /// is about to be written, and OLD cannot be.
    #[cfg(unix)]
    #[test]
    fn a_save_between_the_two_writes_is_kept_and_the_report_says_what_is_left() {
        use std::os::unix::fs::PermissionsExt;
        const OLD: &str = "docs/adr/ADR-1-old.md";
        const NEW: &str = "docs/adr/ADR-2-new.md";
        const THEIRS: &str = "\nA paragraph saved by an editor.\n";
        let dir = Scratch(
            std::env::temp_dir().join(format!("urzua-supersede-race-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir.0);
        std::fs::create_dir_all(dir.0.join("docs/adr")).unwrap();
        std::fs::create_dir_all(dir.0.join(".urzua")).unwrap();
        let root = dir.0.canonicalize().unwrap();
        let config_path = root.join(".urzua/config.yaml");
        std::fs::write(
            &config_path,
            "schema_version: 2\nrules: {relation.supersession-reciprocity: error}\nrecord_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Status]\n    known_fields: [Swap]\n    relation_fields: {supersession: Swap}\n    revision_log: {required: false}\n    statuses: {values: [Accepted, Superseded], success: [Accepted], failure: [Superseded], superseded: Superseded, initial: [Accepted], transitions: {Accepted: [Superseded]}}\n",
        )
        .unwrap();
        let before = "---\nStatus: Accepted\n---\n# T\n";
        for record in [OLD, NEW] {
            std::fs::write(root.join(record), before).unwrap();
        }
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
        let report = execute(open, &args, &|record| {
            if record == Path::new(OLD) {
                let text = std::fs::read_to_string(root.join(NEW)).unwrap();
                std::fs::write(root.join(NEW), text + THEIRS).unwrap();
                let read_only = std::fs::Permissions::from_mode(0o444);
                std::fs::set_permissions(root.join(OLD), read_only).unwrap();
            }
        })
        .unwrap();
        let text = |record| std::fs::read_to_string(root.join(record)).unwrap();
        assert_eq!(text(OLD), before);
        assert_eq!(
            text(NEW),
            format!("---\nStatus: Accepted\nSwap: ADR-1\n---\n# T\n{THEIRS}")
        );
        assert_eq!(report.status, FixStatus::PartialFailure);
        let failed: Vec<_> = report.failed.iter().map(|f| f.record.as_path()).collect();
        let writes: Vec<_> = report.writes.iter().map(|w| w.record.as_path()).collect();
        assert_eq!(
            (failed, writes),
            (vec![Path::new(NEW)], vec![Path::new(NEW)])
        );
        let message = &report.failed[0].error;
        assert!(message.starts_with(&format!(
            "{NEW} changed again after this command wrote it, so it is left as it is, not put back. The other record is not written: could not write {OLD}: the file is read-only."
        )), "{message}");
        let unlogged = report.notices.iter().map(|n| &n.message);
        assert!(
            !unlogged.into_iter().any(|m| m.contains(OLD)),
            "{:?}",
            report.notices
        );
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
