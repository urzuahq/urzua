//! `urzua fix --pin`: the attested way to give a locator its first pin, to move
//! a pin to another locator (`--replace OLD=NEW`) and to drop a pinned locator
//! (`--remove OLD`); `--add` is `fix_pin_add`'s. Each write appends a row `diff.pin-changed-unattested`
//! reads, so a pull request that changes evidence this way passes and one that
//! types a hash by hand does not.

use std::path::PathBuf;
use std::process::ExitCode;

use urzua_core::config::Config;
use urzua_core::conflicts::resolve_first;
use urzua_core::fix::pin::PinnedEntry;
use urzua_core::fix::{Attestation, PinRead, RecordForm};
use urzua_core::locator::{parse_locator, Anchor, Locator};
use urzua_core::placeholders::PIN_REASON;
use urzua_core::record::Record;
use urzua_core::report::{AttestationReport, FixFailure, NextAction, Notice, Report};
use urzua_core::reverify::{apply_reverify, review_locators, FirstPin, ReverifyPlan};

use super::evidence_log::{evidence_log, with_evidence_log, EvidenceLog, LogHistory};
use super::fix::{
    environment_of, refuse, refuse_environment, refuse_usage, repo_relative_ids,
    resolve_attestation, usage_of, validate_reason, Refusal,
};
use super::fix_conflicts::read_for_edit;
use super::fix_from_commit::add_and_pin;
use super::fix_pin_add::add;
use crate::checked_write::Writer;
use crate::emit;
use crate::session::Session;

pub(crate) struct PinArgs<'a> {
    pub apply: bool,
    pub ids: &'a [String],
    pub by: Option<&'a str>,
    pub actor: urzua_core::fix::ActorKind,
    pub reason: Option<&'a str>,
    pub replace: Option<&'a str>,
    pub remove: Option<&'a str>,
    pub add: Option<super::fix_pin_add::Add<'a>>,
    pub base: Option<&'a str>,
    pub from_commit: Option<&'a str>,
}

impl PinArgs<'_> {
    /// The command the lock names.
    fn command(&self) -> &'static str {
        match self.from_commit {
            Some(_) => "fix --from-commit --apply",
            None => "fix --pin --apply",
        }
    }
}

#[derive(serde::Serialize)]
pub(super) struct PinEntryReport {
    pub(super) record: PathBuf,
    pub(super) action: &'static str,
    pub(super) pins: Vec<String>,
    /// The locators `--from-commit` adds to the evidence field before pinning.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) added: Vec<String>,
    /// `code:` and `test:` locators left unpinned, each with why.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) not_pinned: Vec<String>,
    /// Whether the record has no revision log and the write creates one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) creates_revision_log: bool,
    /// Done-means items that still cite a removed pin: `--remove` edits the
    /// evidence field only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) still_cited_by_items: Vec<ItemCopy>,
}

/// A Done-means item whose evidence clause cites the pin.
#[derive(serde::Serialize)]
pub(super) struct ItemCopy {
    item: usize,
    line: usize,
    locator: String,
}

#[derive(serde::Serialize)]
struct PinReport {
    status: &'static str,
    records: Vec<PinEntryReport>,
    failed: Vec<FixFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    identity: Option<AttestationReport>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notices: Vec<Notice>,
    #[serde(skip)]
    failure_action: Option<NextAction>,
    /// The commit `--from-commit` read, for the command `next_action` names.
    #[serde(skip)]
    from_commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision_log_base: Option<urzua_core::report::RevisionLogBase>,
}

impl Report for PinReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(u8::from(!self.failed.is_empty()))
    }
    fn next_action(&self) -> Option<NextAction> {
        if let Some(next) = &self.failure_action {
            return Some(next.clone());
        }
        if self.status != "pins-available" {
            return None;
        }
        if let Some(rev) = &self.from_commit {
            return Some(
                NextAction::runs_as_printed(
                    [
                        "urzua",
                        "fix",
                        "--from-commit",
                        rev.as_str(),
                        "--apply",
                        "--actor",
                        "agent",
                        "--reason",
                        PIN_REASON,
                    ],
                    "the commit's trailers name records whose evidence lacks its changed files"
                        .to_string(),
                )
                .with_input(
                    PIN_REASON,
                    "--reason",
                    "why the commit's changed files carry the record's claim, one line without '|'",
                ),
            );
        }
        let ids: Vec<String> = self
            .records
            .iter()
            .map(|r| r.record.display().to_string())
            .collect();
        let joined = ids.join(",");
        Some(
            NextAction::runs_as_printed(
                [
                    "urzua",
                    "fix",
                    "--pin",
                    "--apply",
                    "--ids",
                    joined.as_str(),
                    "--actor",
                    "agent",
                    "--reason",
                    PIN_REASON,
                ],
                format!(
                    "{} record(s) have unpinned code or test locators",
                    ids.len()
                ),
            )
            .with_input(
                PIN_REASON,
                "--reason",
                "why the pinned code or test carries the record's claim, one line without '|'",
            ),
        )
    }
}

/// An `--ids` entry that names none of `selected`, as a failure naming it.
fn unknown_ids(ids: &[String], selected: &[&Record]) -> Vec<FixFailure> {
    ids.iter()
        .filter(|i| !selected.iter().any(|r| r.path == PathBuf::from(i)))
        .map(|i| FixFailure {
            record: PathBuf::from(i),
            error: "names no record (an entry is a record's repo-relative path)".to_string(),
        })
        .collect()
}

/// The flags of a change to one record name that record, and are not combined.
fn check_flags(args: &PinArgs<'_>) -> Result<(), Refusal> {
    let one_record = args.replace.is_some() || args.remove.is_some() || args.add.is_some();
    if one_record && args.ids.len() != 1 {
        return Err(refuse_usage(
            "urzua fix --pin --add/--replace/--remove changes one record: name it with --ids <record>",
        ));
    }
    if args.replace.is_some() && args.remove.is_some() {
        return Err(refuse_usage(
            "urzua fix --pin takes --replace or --remove, not both",
        ));
    }
    Ok(())
}

/// `error` with what to do first when it refuses a `--replace` or `--remove` of a
/// locator the record cites without a pin.
fn with_first_step(
    args: &PinArgs<'_>,
    record: &Record,
    config: &Config,
    error: String,
) -> (String, Option<NextAction>) {
    let moved = args.replace.and_then(|s| s.split_once('=')).map(|s| s.0);
    (moved.or(args.remove))
        .filter(|_| error.starts_with(NO_PINNED_LOCATOR))
        .and_then(|old| super::fix_pin_add::pin_first(record, config, old.trim(), moved.is_some()))
        .unwrap_or((error, None))
}

pub(crate) fn run(config_path: Option<PathBuf>, args: PinArgs<'_>) -> Result<ExitCode, Refusal> {
    check_flags(&args)?;
    let reason = validate_reason(
        args.apply,
        args.reason,
        &format!("urzua fix --pin --apply: pass --reason {PIN_REASON}; a pin without a reason attests nothing"),
    )
    .map_err(usage_of)?;
    let session = Session::open(config_path).map_err(refuse)?;
    let (repo_root, config) = (&session.repo_root, &session.config);
    let ids = repo_relative_ids(repo_root, args.ids);
    let args = PinArgs { ids: &ids, ..args };
    let commit_plan = match args.from_commit {
        Some(rev) => Some(super::fix_from_commit::plan(&session, rev).map_err(refuse_environment)?),
        None => None,
    };
    if let Some(plan) = commit_plan.as_ref().filter(|p| !p.declared) {
        return Ok(emit(&undeclared_report(plan)));
    }
    if args.apply {
        config
            .attestation
            .reason
            .check(&reason)
            .map_err(|e| refuse_usage(format!("urzua fix --pin --apply: {e}")))?;
    }
    let identity = if args.apply {
        Some(resolve_attestation(args.by, args.actor, repo_root, config).map_err(usage_of)?)
    } else {
        None
    };
    let _lock = args
        .apply
        .then(|| urzua_io::FixLock::acquire(repo_root, args.command()).map_err(environment_of))
        .transpose()?;
    let texts = crate::file_texts::FileTexts::new(repo_root.clone(), config);
    let read = |l: &Locator| crate::pins::read_pin(repo_root, config, &texts, l);
    let (selected, mut failed, mut notices) = select(&session, commit_plan.as_ref(), args.ids);
    let mut done = Vec::new();
    let history = LogHistory::resolve(repo_root, args.base)
        .map_err(|e| refuse_environment(format!("urzua fix --pin: {e}")))?;
    let write = identity.as_ref().map(|w| Write {
        history: &history,
        session: &session,
        attestation: &w.attestation,
        reason: &reason,
    });
    let mut failure_action = None;
    for record in selected {
        let proposed = commit_plan
            .as_ref()
            .and_then(|p| p.targets.iter().find(|t| t.record == record.path));
        let paths = (config, repo_root.as_path());
        let dispatch = |write: Option<&Write<'_>>| match (proposed, args.replace, args.remove) {
            (Some(t), _, _) => add_and_pin(record, &t.proposed, (repo_root, config), &read, write),
            (_, Some(spec), _) => replace(record, config, &read, spec, write),
            (_, _, Some(old)) => remove(record, config, repo_root, old, write),
            _ => match args.add {
                Some(added) => add(record, paths, &read, added, write),
                None => first_pins(record, config, &read, write, !args.ids.is_empty()),
            },
        };
        let outcome = planned_outcome(
            &history,
            config,
            record,
            &dispatch,
            write.as_ref(),
            &mut failure_action,
        );
        if let Ok(Some(entry)) = &outcome {
            notices.extend(uncommitted_notices(repo_root, entry));
        }
        match outcome {
            Ok(Some(entry)) => done.push(entry),
            Ok(None) => {}
            Err(error) => {
                let (error, next) = with_first_step(&args, record, config, error);
                failure_action = failure_action.or(next);
                failed.push(FixFailure {
                    record: record.path.clone(),
                    error,
                });
            }
        }
    }
    let created = done.iter().any(|e| e.creates_revision_log);
    let changes = done.iter().any(|e| e.action != "unchanged");
    Ok(emit(&PinReport {
        status: report_status(args.apply, !changes, failed.is_empty()),
        records: done,
        failed,
        identity: identity.map(|i| i.report),
        notices: notices.into_iter().chain(history.notice(created)).collect(),
        failure_action,
        from_commit: args.from_commit.map(str::to_string),
        revision_log_base: history.report(created),
    }))
}

/// The report for `--from-commit` when no trailer is declared: nothing was read.
fn undeclared_report(plan: &super::fix_from_commit::Plan) -> PinReport {
    PinReport {
        status: "no-trailers-declared",
        records: Vec::new(),
        failed: Vec::new(),
        identity: None,
        notices: plan.notices.clone(),
        failure_action: None,
        from_commit: None,
        revision_log_base: None,
    }
}

/// The records a run works on, with the failures and notices that selection
/// raises: those a commit's trailers name, else those `--ids` names (or all).
fn select<'a>(
    session: &'a Session,
    plan: Option<&super::fix_from_commit::Plan>,
    ids: &[String],
) -> (Vec<&'a Record>, Vec<FixFailure>, Vec<Notice>) {
    let selected: Vec<&Record> = session
        .records
        .iter()
        .filter(|r| match plan {
            Some(plan) => plan.targets.iter().any(|t| t.record == r.path),
            None => ids.is_empty() || ids.iter().any(|i| r.path == PathBuf::from(i)),
        })
        .collect();
    match plan {
        Some(plan) => (selected, plan.failed.clone(), plan.notices.clone()),
        None => {
            let failed = unknown_ids(ids, &selected);
            (selected, failed, Vec::new())
        }
    }
}

fn report_status(apply: bool, none_done: bool, none_failed: bool) -> &'static str {
    match (apply, none_done, none_failed) {
        (_, _, false) => "partial-failure",
        (true, _, true) => "applied",
        (false, true, true) => "ok",
        (false, false, true) => "pins-available",
    }
}

pub(super) type PinOutcome = Result<Option<PinEntryReport>, String>;

/// One record's outcome. The listing runs first, writing nothing, so a record
/// the log plan refuses is never written and is refused the same way in both
/// modes; the refusal's command, if any, fills `failure_action` once.
fn planned_outcome(
    history: &LogHistory<'_>,
    config: &Config,
    record: &Record,
    dispatch: &dyn Fn(Option<&Write<'_>>) -> PinOutcome,
    write: Option<&Write<'_>>,
    failure_action: &mut Option<NextAction>,
) -> PinOutcome {
    let listed = dispatch(None).and_then(|entry| {
        entry
            .map(|entry| Ok((entry, read_for_edit(history.repo_root(), &record.path)?)))
            .transpose()
    });
    let (entry, content) = match listed {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(None),
        Err(error) => {
            if let Some(first) = resolve_first([error.as_str()]) {
                *failure_action = Some(first);
            }
            return Err(error);
        }
    };
    let plan = evidence_log(
        history,
        config,
        Some(&record.record_type),
        &record.path,
        &content,
        "write",
    );
    let creates = match plan {
        EvidenceLog::Refused(error, next) => {
            if failure_action.is_none() {
                *failure_action = next;
            }
            return Err(error);
        }
        plan => matches!(plan, EvidenceLog::Create(_)),
    };
    let written = match write {
        Some(w) => dispatch(Some(w))?,
        None => Some(entry),
    };
    Ok(written.map(|e| PinEntryReport {
        creates_revision_log: creates,
        ..e
    }))
}

pub(super) struct Write<'a> {
    history: &'a LogHistory<'a>,
    session: &'a Session,
    attestation: &'a Attestation,
    reason: &'a str,
}

impl Write<'_> {
    /// Writes `edit(content)` to the record, refused under a path gate.
    pub(super) fn apply(
        &self,
        record: &Record,
        edit: impl FnOnce(&str, (&str, &Attestation, &str)) -> Result<String, String>,
    ) -> Result<(), String> {
        let config = &self.session.config;
        let (root, gates) = (&self.session.repo_root, config.authority.as_ref());
        let target = Writer::attested(root, gates, self.attestation).check(&record.path)?;
        let fresh = read_for_edit(&self.session.repo_root, &record.path)?;
        let (fresh, created) = with_evidence_log(
            self.history,
            config,
            Some(&record.record_type),
            &record.path,
            &fresh,
            "write",
        )?;
        let today = urzua_io::today();
        let reason = if created {
            format!("{} {}", self.reason, self.history.row_note())
        } else {
            self.reason.to_string()
        };
        let new = edit(&fresh, (&today, self.attestation, &reason))?;
        target
            .replace(&new)
            .map_err(|e| format!("could not write: {e}"))
    }
}

/// The categories `--pin` gives a first pin: `code`, `test` and every category
/// `embodiment.tiers` declares (`MILE-405`).
pub(super) fn first_pin_categories(config: &Config) -> Vec<String> {
    ["code", "test"]
        .into_iter()
        .chain(config.embodiment.declared_categories())
        .map(str::to_string)
        .collect()
}

/// Pins every unpinned `code:`, `test:` or declared-category locator of the
/// record. A record with none is skipped when listing everything and failed
/// when named.
fn first_pins(
    record: &Record,
    config: &Config,
    read: &dyn Fn(&Locator) -> PinRead,
    write: Option<&Write<'_>>,
    named: bool,
) -> Result<Option<PinEntryReport>, String> {
    let categories = first_pin_categories(config);
    let review = review_locators(record, config, &categories, read);
    let pins = FirstPin::from_review(&review.locators);
    let not_pinned: Vec<String> = review
        .locators
        .iter()
        .filter(|l| !l.pinned && l.check == urzua_core::reverify::LocatorCheck::Unresolved)
        .filter(|l| categories.contains(&l.category))
        .map(|l| {
            format!(
                "{}: {}",
                l.locator,
                l.reason.as_deref().unwrap_or("does not resolve")
            )
        })
        .collect();
    if pins.is_empty() {
        return match (named, not_pinned.is_empty()) {
            (_, false) => Err(format!(
                "nothing could be pinned: {}",
                not_pinned.join("; ")
            )),
            (true, true) => Err(format!(
                "no unpinned locator of a category --pin pins ({})",
                categories.join(", ")
            )),
            (false, true) => Ok(None),
        };
    }
    if let Some(w) = write {
        let form = RecordForm::of(config, &record.record_type);
        let plan = ReverifyPlan {
            review: &review,
            pins: &pins,
            repins: &[],
            renewal: None,
        };
        w.apply(record, |text, (today, att, reason)| {
            apply_reverify(text, &plan, today, att, reason, &form)
        })?;
    }
    Ok(Some(PinEntryReport {
        record: record.path.clone(),
        action: "pin",
        added: Vec::new(),
        pins: pins
            .iter()
            .map(|p| format!("{}@sha256:{}", p.display, p.hash))
            .collect(),
        not_pinned,
        creates_revision_log: false,
        still_cited_by_items: Vec::new(),
    }))
}

/// How the refusal of a locator the record does not pin begins.
const NO_PINNED_LOCATOR: &str = "the record has no pinned locator";

/// What `locator` hashes to now, or why it does not.
pub(super) fn hash_now(
    locator: &Locator,
    read: &dyn Fn(&Locator) -> PinRead,
) -> Result<String, String> {
    match read(locator) {
        PinRead::Current { hash, .. } => Ok(hash),
        PinRead::Failed(why) => Err(why),
        PinRead::Unreadable => Err(format!(
            "{} cannot be read: it is missing, or git does not track it (`git add` a new file first)",
            locator.path
        )),
    }
}

/// The pinned entry of `record`'s evidence whose locator is `name`.
fn pinned_entry(record: &Record, config: &Config, name: &str) -> Result<PinnedEntry, String> {
    let field = urzua_core::rules::relation_field_name(
        config,
        &record.record_type,
        urzua_core::config::RelationRole::EmbodimentLocator,
    );
    let text = urzua_core::rules::evidence_text(record, field).unwrap_or_default();
    let (tier, name) = match name.split_once(':') {
        Some((c, rest)) if config.embodiment.knows_category(c) => (Some(c), rest),
        _ => (None, name),
    };
    let found: Vec<PinnedEntry> = urzua_core::locator::realized_by_locators(&text)
        .into_iter()
        .filter(|e| tier.is_none_or(|t| t == e.category))
        .filter_map(|e| {
            let l = e.parsed.ok()?;
            match (&l.anchor, l.display() == name) {
                (Some(Anchor::Pin(h)), true) => Some(PinnedEntry {
                    category: e.category.clone(),
                    spelling: l.spelling.clone(),
                    hash: h.clone(),
                }),
                _ => None,
            }
        })
        .collect();
    match found.first() {
        Some(e) if found.iter().all(|f| f == e) => Ok(e.clone()),
        Some(e) if found.iter().any(|f| f.category != e.category) => {
            let mut tiers: Vec<&str> = found.iter().map(|f| f.category.as_str()).collect();
            tiers.sort_by_key(|t| {
                urzua_core::locator::CATEGORIES
                    .iter()
                    .copied()
                    .chain(config.embodiment.declared_categories())
                    .position(|c| c == *t)
            });
            tiers.dedup();
            let spellings: Vec<String> = tiers.iter().map(|t| format!("`{t}:{name}`")).collect();
            Err(format!(
                "'{name}' is cited in more than one tier: name the one to change as {}",
                spellings.join(" or ")
            ))
        }
        Some(_) => Err(format!(
            "'{name}' is pinned at more than one hash: re-pin with `urzua fix --rebaseline` first"
        )),
        None => Err(format!(
            "{NO_PINNED_LOCATOR} '{name}' (name it as `path` or `path#scope`, without the pin)"
        )),
    }
}

fn replace(
    record: &Record,
    config: &Config,
    read: &dyn Fn(&Locator) -> PinRead,
    spec: &str,
    write: Option<&Write<'_>>,
) -> Result<Option<PinEntryReport>, String> {
    let (old_name, new_text) = spec
        .split_once('=')
        .ok_or("--replace takes OLD=NEW: the pinned locator and the one that replaces it")?;
    let old = pinned_entry(record, config, old_name.trim())?;
    let new_text = new_text.trim();
    let (category, spelling) = match new_text.split_once(':') {
        Some((c, s)) if first_pin_categories(config).iter().any(|k| k == c) => (c.to_string(), s),
        _ => (old.category.clone(), new_text),
    };
    let locator =
        parse_locator(spelling).map_err(|e| format!("'{spelling}' is not a locator: {e}"))?;
    if locator.anchor.is_some() {
        return Err(format!(
            "name the new locator without a pin: '{}'",
            locator.spelling
        ));
    }
    let hash = hash_now(&locator, read)?;
    let new = PinnedEntry {
        category,
        spelling: locator.spelling.clone(),
        hash,
    };
    if let Some(w) = write {
        let form = RecordForm::of(config, &record.record_type);
        w.apply(record, |text, ctx| {
            urzua_core::fix::pin::apply_replace(text, &old, &new, ctx, &form)
        })?;
    }
    Ok(Some(PinEntryReport {
        record: record.path.clone(),
        action: "replace",
        pins: vec![old.text(), new.text()],
        added: Vec::new(),
        not_pinned: Vec::new(),
        creates_revision_log: false,
        still_cited_by_items: Vec::new(),
    }))
}

/// `record` as `text` reads it, with its Done-means items.
fn reread(record: &Record, config: &Config, text: &str) -> Record {
    let mut fresh = Record::parse_declared(config, record.path.clone(), &record.record_type, text);
    urzua_core::rules::attach_done_items_to(&mut fresh, config, text);
    fresh
}

fn remove(
    record: &Record,
    config: &Config,
    repo_root: &std::path::Path,
    old_name: &str,
    write: Option<&Write<'_>>,
) -> Result<Option<PinEntryReport>, String> {
    let old = pinned_entry(record, config, old_name.trim())?;
    let field = urzua_core::rules::relation_field_name(
        config,
        &record.record_type,
        urzua_core::config::RelationRole::EmbodimentLocator,
    );
    let mut removal = None;
    if let Some(w) = write {
        let form = RecordForm::of(config, &record.record_type);
        w.apply(record, |text, ctx| {
            let found = urzua_core::fix::pin::locate_removal(
                &reread(record, config, text),
                text,
                field,
                &old,
            )?;
            let edited = urzua_core::fix::pin::apply_remove(
                text,
                &old,
                (found.span, found.whole_clause.as_deref()),
                ctx,
                &form,
            );
            removal = Some(found);
            edited
        })?;
    } else {
        let text = urzua_io::read_to_string(&repo_root.join(&record.path))
            .map_err(|e| format!("could not read the record to find its items: {e}"))?;
        let fresh = reread(record, config, &text);
        removal = Some(urzua_core::fix::pin::locate_removal(
            &fresh, &text, field, &old,
        )?);
    }
    let remaining = removal.map(|r| r.remaining).unwrap_or_default();
    Ok(Some(PinEntryReport {
        record: record.path.clone(),
        action: "remove",
        pins: vec![old.text()],
        added: Vec::new(),
        not_pinned: Vec::new(),
        creates_revision_log: false,
        still_cited_by_items: remaining
            .into_iter()
            .map(|(item, line)| ItemCopy {
                item,
                line,
                locator: old.text(),
            })
            .collect(),
    }))
}

/// A pin is of the working tree at the time of pinning: a pinned file with
/// uncommitted changes is named, so no one commits a pin that matches no
/// committed content by accident.
fn uncommitted_notices(repo_root: &std::path::Path, entry: &PinEntryReport) -> Vec<Notice> {
    let skip = usize::from(entry.action == "replace");
    entry
        .pins
        .iter()
        .skip(skip)
        .filter_map(|p| {
            let spelling = p.split("@sha256:").next()?;
            let spelling = spelling.split_once(':').map_or(spelling, |(c, rest)| {
                if urzua_core::locator::is_category_name(c) { rest } else { spelling }
            });
            let path = parse_locator(spelling).ok()?.path;
            let out = urzua_io::git::stdout_in(repo_root, &["status", "--porcelain", "--ignore-submodules=none", "--", &path]).ok()?;
            (!out.is_empty()).then(|| {
                Notice::new(
                    urzua_core::report::NoticeSeverity::Warning,
                    "pin-uncommitted".to_string(),
                    format!(
                        "{path} has uncommitted changes: the pin is of the working tree now; commit the file with the record so the pin matches committed content"
                    ),
                )
            })
        })
        .collect()
}
