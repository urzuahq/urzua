//! `urzua fix` (SPEC-8): detect mode only (ADR-0015 §3) is read-only, safe
//! in CI. Apply mode (`--ids`, `--by`, `--force`) writes computed values
//! back, gated hard.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::config::{Config, RuleLevel};
use urzua_core::fix::{Attestation, FailedPin, Rebaseline, Repair};
use urzua_core::record::Record;
use urzua_core::report::FailureKind;
use urzua_core::report::{
    CouldNotRun, Failure, FixFailure, FixReport, FixStatus, NextAction, Notice, NoticeSeverity,
    Population,
};

use super::evidence_log::{evidence_log, with_evidence_log, EvidenceLog, LogHistory};
use crate::session::Session;
use crate::{emit, NOTICE_IDENTITY};

/// The `urzua fix` command line, gathered so `run` stays one argument wide.
pub struct FixArgs {
    pub paths: Vec<PathBuf>,
    pub stdin_path: Option<PathBuf>,
    pub tier: u8,
    pub apply: bool,
    pub ids: Vec<String>,
    pub by: Option<String>,
    pub actor: urzua_core::fix::ActorKind,
    pub force: bool,
    pub rebaseline: bool,
    pub conflicts: bool,
    pub reason: Option<String>,
    pub pin: bool,
    pub replace: Option<String>,
    pub remove: Option<String>,
    pub base: Option<String>,
    pub from_commit: Option<String>,
}

/// Why a command could not run: the sentence `urzua` prints as `not-run`.
pub(crate) type Refusal = Failure;

pub(crate) fn refuse(reason: impl Into<Failure>) -> Refusal {
    reason.into()
}

pub(crate) fn refuse_environment(reason: impl Into<String>) -> Refusal {
    Failure::of(FailureKind::Environment, reason)
}

pub(crate) fn usage_of(reason: impl std::fmt::Display) -> Refusal {
    Failure::of(FailureKind::Usage, reason.to_string())
}

pub(crate) fn environment_of(reason: impl std::fmt::Display) -> Refusal {
    Failure::of(FailureKind::Environment, reason.to_string())
}

/// A refusal because the flags given cannot be combined or are incomplete.
pub(crate) fn refuse_usage(reason: impl Into<String>) -> Refusal {
    Failure::of(FailureKind::Usage, reason)
}

/// A refusal because the configuration does not enable what the command needs.
pub(crate) fn refuse_config(reason: impl Into<String>) -> Refusal {
    Failure::of(FailureKind::Config, reason)
}

pub fn run(config_path: Option<PathBuf>, args: FixArgs) -> ExitCode {
    run_checked(config_path, args).unwrap_or_else(|e| emit(&CouldNotRun::from_failure(e)))
}

/// Whether `rule` runs: declared above `off`, or on by declaration.
pub(crate) fn rule_enabled(config: &Config, rule: &str) -> bool {
    urzua_core::rules::effective_level(config, rule) != RuleLevel::Off
}

/// `run` with every refusal as an `Err`, so each step can stop with `?`.
fn run_checked(config_path: Option<PathBuf>, mut args: FixArgs) -> Result<ExitCode, Refusal> {
    if args.pin || args.replace.is_some() || args.remove.is_some() || args.from_commit.is_some() {
        return run_pin(config_path, &args);
    }
    let reason = check_usage(&args)?;
    if args.conflicts {
        return Ok(super::fix_conflicts::run(
            config_path,
            super::fix_conflicts::ConflictsArgs {
                apply: args.apply,
                ids: &args.ids,
                force: args.force,
                by: args.by.as_deref(),
                actor: args.actor,
            },
        ));
    }
    let Session {
        repo_root,
        config,
        discovered,
        mut records,
        ..
    } = Session::open(config_path).map_err(refuse)?;
    args.ids = repo_relative_ids(&repo_root, &args.ids);
    // `PATHS` narrow what is examined, drifted and repaired (`MILE-159`); the
    // corpus a back-pointer resolves against stays whole. A path that matches
    // no record is a failure naming it, never a silent skip.
    let (scoped, unmatched, proposed) = select_scope(&repo_root, &config, &mut records, &args)?;
    if args.rebaseline && args.apply {
        config
            .attestation
            .reason
            .check(&reason)
            .map_err(|e| refuse_usage(format!("urzua fix --rebaseline --apply: {e}")))?;
    }
    // A re-pin compares hashes and needs neither repair rule: it is the fix
    // `embodiment.pin-stale` suggests, and that rule is on by default.
    if args.rebaseline {
        let history = LogHistory::resolve(&repo_root, args.base.as_deref())
            .map_err(|e| refuse_usage(format!("urzua fix --rebaseline: {e}")))?;
        return Ok(run_rebaseline(RebaselineArgs {
            repo_root: &repo_root,
            config: &config,
            records: &records,
            scoped: &scoped,
            unmatched,
            apply: args.apply,
            ids: &args.ids,
            force: args.force,
            by: args.by.as_deref(),
            actor: args.actor,
            reason: &reason,
            after_lock: &|| {},
            history: &history,
        }));
    }
    // Drift is the expensive part (several `git` subprocesses per record) and
    // its only consumer is `embodiment.consistency`; with that rule off `fix`
    // has no embodiment verdict to repair, so say so instead of computing a
    // verdict from an empty drift set (`MILE-159`, as `check` gates it). The
    // `Status` repair (`MILE-183`) is the other thing `fix` writes, and needs
    // no drift, so `status.delivery-agreement` being on is enough to proceed.
    if !rule_enabled(&config, urzua_core::rules::RULE_EMBODIMENT_CONSISTENCY)
        && !rule_enabled(&config, urzua_core::rules::RULE_STATUS_DELIVERY_AGREEMENT)
        && !urzua_core::fix::inverse::any_enabled(&config)
    {
        return Err(refuse_config(
            "urzua fix repairs the Embodiment field that embodiment.consistency judges, the Status that status.delivery-agreement judges and the missing inverse of a relation that relation.pair-reciprocity and relation.supersession-reciprocity judge, and those rules are off or undeclared in the configuration: nothing to repair",
        ));
    }
    let tree = Tree {
        repo_root: &repo_root,
        config: &config,
        discovered: &discovered,
        records: &records,
    };
    let detected = detect_repairs_in(&tree, &scoped, proposed.as_deref())?;
    if !args.apply {
        let (repairs, unmatched) = narrow_to_ids(
            detected.repairs,
            |r| r.record.display().to_string(),
            &args.ids,
            unmatched,
            "matched no pending repair (an entry is a record's repo-relative path, e.g. docs/adr/ADR-1-title.md)",
        );
        let mut report = build_fix_report(
            detected.population,
            repairs,
            unmatched,
            None,
            false,
            detected.notices,
        );
        report.failure_action = unmatched_action(&report, false);
        return Ok(emit(&report));
    }
    apply_repairs(&tree, &args, detected, unmatched)
}

/// `--ids` entries as the repo-relative, `/`-separated paths a record is
/// matched by. An entry that is `./`-prefixed, absolute inside the repository
/// or written with the OS separator names the same record as its plain form;
/// one that leaves the repository is kept as written, so it fails naming it.
pub(crate) fn repo_relative_ids(repo_root: &Path, ids: &[String]) -> Vec<String> {
    ids.iter()
        .map(|id| repo_relative_id(repo_root, id))
        .collect()
}

fn repo_relative_id(repo_root: &Path, id: &str) -> String {
    use std::path::Component;
    let path = Path::new(id);
    let rel = if path.is_absolute() {
        match crate::discovery::relative_to_root(repo_root, path) {
            Ok(rel) => rel,
            Err(_) => return id.to_string(),
        }
    } else {
        path.to_path_buf()
    };
    let mut parts: Vec<String> = Vec::new();
    for component in rel.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir if parts.pop().is_some() => {}
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            _ => return id.to_string(),
        }
    }
    parts.join("/")
}

/// The pending-repairs listing when a failure names an `--ids` entry that
/// matched nothing.
fn unmatched_action(report: &FixReport, rebaseline: bool) -> Option<NextAction> {
    report
        .failed
        .iter()
        .any(|f| f.error.contains("--ids entry"))
        .then(|| pending_action(rebaseline))
}

/// The dry-run that lists what is pending: what to run after a failure that
/// names an entry no repair matched.
fn pending_action(rebaseline: bool) -> NextAction {
    if rebaseline {
        NextAction::runs_as_printed(
            ["urzua", "fix", "--rebaseline"],
            "lists the stale pins pending a re-pin, by repo-relative path".to_string(),
        )
    } else {
        NextAction::runs_as_printed(
            ["urzua", "fix"],
            "lists the repairs pending, each record by its repo-relative path".to_string(),
        )
    }
}

/// The usage errors of the command line that need no repository, in the order
/// they are reported; the validated `--reason` (empty when none applies).
/// `fix --pin`, with the flags that belong to other modes refused.
fn run_pin(config_path: Option<PathBuf>, args: &FixArgs) -> Result<ExitCode, Refusal> {
    if args.from_commit.is_some() {
        check_from_commit_usage(args)?;
    } else if !args.pin {
        return Err(refuse_usage("--replace and --remove belong to --pin: `urzua fix --pin --replace OLD=NEW` or `--remove OLD`"));
    }
    if args.rebaseline
        || args.conflicts
        || args.stdin_path.is_some()
        || !args.paths.is_empty()
        || args.force
    {
        return Err(refuse_usage("urzua fix --pin cannot be combined with --rebaseline, --conflicts, --stdin-path, --force or PATHS (--ids names the records)"));
    }
    if args.apply && args.ids.is_empty() && args.from_commit.is_none() {
        return Err(refuse_usage(
            "urzua fix --pin --apply: pass --ids <record,...>; a pin is attested record by record",
        ));
    }
    if !args.apply
        && (args.by.is_some()
            || args.actor != urzua_core::fix::ActorKind::Unspecified
            || args.reason.is_some())
    {
        return Err(refuse_usage("urzua fix --pin: --by, --actor and --reason belong to --apply; without it nothing is written"));
    }
    super::fix_pin::run(
        config_path,
        super::fix_pin::PinArgs {
            apply: args.apply,
            ids: &args.ids,
            by: args.by.as_deref(),
            actor: args.actor,
            reason: args.reason.as_deref(),
            replace: args.replace.as_deref(),
            remove: args.remove.as_deref(),
            base: args.base.as_deref(),
            from_commit: args.from_commit.as_deref(),
        },
    )
}

/// The flags `--from-commit` cannot be combined with: the records come from
/// the commit's trailers, and it is its own mode.
fn check_from_commit_usage(args: &FixArgs) -> Result<(), Refusal> {
    if args.pin
        || args.replace.is_some()
        || args.remove.is_some()
        || args.rebaseline
        || args.conflicts
        || args.stdin_path.is_some()
        || !args.paths.is_empty()
        || args.force
        || !args.ids.is_empty()
    {
        return Err(refuse_usage("urzua fix --from-commit takes the records from the commit's trailers: it cannot be combined with --pin, --replace, --remove, --rebaseline, --conflicts, --stdin-path, --force, --ids or PATHS"));
    }
    Ok(())
}

fn check_usage(args: &FixArgs) -> Result<String, Refusal> {
    if args.base.is_some() && !args.rebaseline {
        return Err(refuse_usage(
            "--base belongs to --rebaseline and --pin: the ref whose merge-base copy of a record is read before a revision log is created",
        ));
    }
    if args.tier != 1 {
        return Err(refuse_usage(
            "--tier accepts only 1: the one tier-2 repair built, the missing inverse of a relation, runs in every run without it, and tier 3 is not built",
        ));
    }
    if args.apply && args.ids.is_empty() && !args.force {
        return Err(refuse_usage(
            "urzua fix --apply: pass --ids <record,...> or --force (never the default)",
        ));
    }
    // `--force`, `--by` and `--actor` belong to a write; without `--apply` they
    // would be silently ignored, so they are a usage error (`--ids` instead
    // narrows the dry-run report).
    if !args.apply
        && (args.force
            || args.by.is_some()
            || args.actor != urzua_core::fix::ActorKind::Unspecified)
    {
        return Err(refuse_usage(
            "urzua fix --force, --by and --actor belong to --apply: without it nothing is written, so they would be ignored (--ids alone narrows the dry-run report)",
        ));
    }
    if args.conflicts
        && (args.rebaseline
            || args.stdin_path.is_some()
            || args.reason.is_some()
            || !args.paths.is_empty())
    {
        return Err(refuse_usage(
            "urzua fix --conflicts works on every record git lists as unmerged and writes no person's reason: it cannot be combined with --rebaseline, --stdin-path, --reason or PATHS (--ids narrows it)",
        ));
    }
    if args.rebaseline && args.stdin_path.is_some() {
        return Err(refuse_usage(
            "urzua fix --rebaseline works on files in the tree: it cannot be combined with --stdin-path",
        ));
    }
    if !args.rebaseline && args.reason.is_some() {
        return Err(refuse_usage(
            "urzua fix --reason belongs to --rebaseline, --pin and --from-commit: a repair of Embodiment, a Status or a missing inverse records its computation, not a reason",
        ));
    }
    let reason = validate_reason(
        args.rebaseline && args.apply,
        args.reason.as_deref(),
        "urzua fix --rebaseline --apply: pass --reason <why the evidence still holds>; a re-pin without a reason is a rubber stamp",
    )
    .map_err(usage_of)?;
    if args.stdin_path.is_some()
        && (args.apply
            || args.force
            || !args.ids.is_empty()
            || args.by.is_some()
            || !args.paths.is_empty())
    {
        return Err(refuse_usage(
            "urzua fix --stdin-path judges proposed content and writes nothing: it cannot be combined with PATHS, --apply, --ids, --by or --force",
        ));
    }
    Ok(reason)
}

/// The records `fix` examines, the `PATHS` that matched none, and the proposed
/// content when `--stdin-path` supplies it.
type Scope = (Vec<Record>, Vec<(PathBuf, String)>, Option<String>);

fn select_scope(
    repo_root: &Path,
    config: &Config,
    records: &mut Vec<Record>,
    args: &FixArgs,
) -> Result<Scope, Refusal> {
    let Some(stdin_path) = &args.stdin_path else {
        let (scoped, unmatched) = scope_records(repo_root, &args.paths, records);
        return Ok((scoped, unmatched, None));
    };
    // The proposed content replaces the on-disk record (or adds a new one)
    // for this one path; nothing else is examined or drifted.
    let rel = crate::discovery::relative_to_root(repo_root, stdin_path).map_err(usage_of)?;
    let mut content = String::new();
    if let Err(e) = std::io::Read::read_to_string(&mut std::io::stdin(), &mut content) {
        return Err(refuse_environment(format!(
            "could not read the proposed content from stdin: {e}"
        )));
    }
    let record =
        crate::discovery::parse_prospective_record(config, &rel, &content).map_err(usage_of)?;
    records.retain(|r| r.path != rel);
    records.push(record.clone());
    Ok((vec![record], Vec::new(), Some(content)))
}

/// The loaded repository a `fix` pass reads.
struct Tree<'a> {
    repo_root: &'a Path,
    config: &'a Config,
    discovered: &'a urzua_io::DiscoveredFiles,
    records: &'a [Record],
}

/// What the detect pass found: the population, the pending repairs and the
/// notices the report carries.
struct Detected {
    population: Population,
    repairs: Vec<Repair>,
    notices: Vec<Notice>,
    /// Records whose pinned evidence changed: `fix --rebaseline`'s, not ours.
    pinned_drift: Vec<PathBuf>,
}

/// The detect pass of Tier 1: drift, back-pointer evidence and the repairs
/// `scoped` needs. `proposed` is the `--stdin-path` content, if any.
fn detect_repairs_in(
    tree: &Tree<'_>,
    scoped: &[Record],
    proposed: Option<&str>,
) -> Result<Detected, Refusal> {
    let Tree {
        repo_root,
        config,
        discovered,
        records,
    } = *tree;
    let drift = if !rule_enabled(config, urzua_core::rules::RULE_EMBODIMENT_CONSISTENCY) {
        Default::default()
    } else {
        match proposed {
            Some(content) => crate::discovery::compute_drifted_records_for_content(
                repo_root, scoped, config, content,
            ),
            None => crate::discovery::compute_drifted_records(repo_root, scoped, config),
        }
    };
    let mut notices = crate::discovery::drift_notices(drift.shallow, &drift.git_problems);
    let pinned_drift = urzua_core::fix::pinned_drift_records(
        scoped,
        config,
        &drift.drifted,
        &stale_pinned(repo_root, config, scoped),
    );
    notices.extend(pinned_drift_notice(&pinned_drift));
    let back_pointed =
        back_pointer_evidence(repo_root, discovered, config, records).map_err(environment_of)?;
    // The derived-blocked records (`ADR-96` section 7): `fix` writes no
    // `progress` status to one. Computed only when a type is opted in.
    let blocked = if scoped.iter().any(|r| r.items.is_some()) {
        urzua_core::rules::derived_blocked_records(records, config)
    } else {
        Default::default()
    };
    let (population, repairs, unevidenced) =
        crate::file_texts::with_locator_env(repo_root, config, &discovered.paths, records, |env| {
            let ctx = urzua_core::rules::DeliveryContext {
                back_pointed: &back_pointed,
                env,
                blocked: &blocked,
            };
            let notices = urzua_core::fix::unevidenced_successes(scoped, config, &ctx);
            let (population, repairs) =
                urzua_core::fix::detect_repairs(scoped, config, &drift.drifted, &drift.fresh, &ctx);
            (population, repairs, notices)
        });
    notices.extend(with_excused_notice(unevidenced, &back_pointed));
    // A changed pinned file is re-pinned with a reason (`fix --rebaseline`),
    // never answered by writing the drift state, which would quiet the finding
    // while the pin stays stale.
    let repairs: Vec<Repair> = repairs
        .into_iter()
        .filter(|r| {
            !(pinned_drift.contains(&r.record) && config.embodiment.is_drift(&r.computed_value))
        })
        .collect();
    let mut repairs = repairs;
    let (inverses, inverse_notices) = urzua_core::fix::inverse::detect(records, scoped, config);
    repairs.extend(inverses);
    notices.extend(inverse_notices);
    Ok(Detected {
        population,
        repairs,
        notices,
        pinned_drift,
    })
}

/// The records of `scoped` with a pinned locator that no longer hashes to its
/// pin, as `fix --rebaseline` lists them.
fn stale_pinned(
    repo_root: &Path,
    config: &Config,
    scoped: &[Record],
) -> std::collections::HashSet<PathBuf> {
    let texts = crate::file_texts::FileTexts::new(repo_root.to_path_buf(), config);
    let read = |locator: &urzua_core::locator::Locator| {
        crate::pins::read_pin(repo_root, config, &texts, locator)
    };
    let (_, found, _) = urzua_core::fix::detect_rebaselines(scoped, config, &read);
    found.into_iter().map(|r| r.record).collect()
}

/// The notice naming the records whose pinned evidence changed: `fix` does
/// not write their drift state, and the re-pin listing is their next step.
fn pinned_drift_notice(records: &[PathBuf]) -> Option<Notice> {
    if records.is_empty() {
        return None;
    }
    let ids: Vec<String> = records.iter().map(|p| p.display().to_string()).collect();
    let mut detail = std::collections::BTreeMap::new();
    detail.insert(
        "records".to_string(),
        urzua_core::report::DetailValue::List(ids.clone()),
    );
    Some(Notice {
        severity: NoticeSeverity::Warning,
        subject: urzua_core::report::NOTICE_PINNED_DRIFT.to_string(),
        message: format!(
            "{} cite{} a pinned file that changed since it was pinned: fix does not write the drift state over a stale pin; read each diff, then `urzua fix --rebaseline --ids {}` lists the pins and its next_action is the attested re-pin",
            if ids.len() == 1 { "1 record".to_string() } else { format!("{} records", ids.len()) },
            if ids.len() == 1 { "s" } else { "" },
            ids.join(",")
        ),
        detail: Some(detail),
    })
}

/// `fix --apply`: write the selected repairs, each under the lock and after a
/// re-read, and report what was applied and what failed.
fn apply_repairs(
    tree: &Tree<'_>,
    args: &FixArgs,
    detected: Detected,
    unmatched: Vec<(PathBuf, String)>,
) -> Result<ExitCode, Refusal> {
    let identity = resolve_attestation(args.by.as_deref(), args.actor, tree.repo_root, tree.config)
        .map_err(usage_of)?;
    let _lock = urzua_io::FixLock::acquire(tree.repo_root).map_err(environment_of)?;

    let today = urzua_io::today();
    let selected: Vec<_> = detected
        .repairs
        .into_iter()
        .filter(|r| args.force || args.ids.contains(&r.record.display().to_string()))
        .collect();

    let mut applied = Vec::new();
    let mut failed = unmatched;
    // An `--ids` entry that selected nothing is a failure naming it, not a
    // clean `ok`: the selector is matched against a record's repo-relative
    // path, and a typo or a record id (`ADR-1`) would otherwise read as
    // "checked, nothing to do" while a repair is still pending. `--force`
    // selects every repair regardless, so it has no selectors to miss.
    if !args.force {
        let missing = missing_ids(
            &selected,
            |r| r.record.display().to_string(),
            &args.ids,
            "matched no pending repair (an entry is a record's repo-relative path, e.g. docs/adr/ADR-1-title.md)",
        );
        failed.extend(missing.into_iter().map(|(id, why)| {
            if detected.pinned_drift.contains(&id) {
                let why = format!(
                    "a pinned file of '{}' changed since it was pinned, and fix does not write the drift state over a stale pin: read the diff, then `urzua fix --rebaseline --ids {}` lists the pins to re-pin",
                    id.display(),
                    id.display()
                );
                (id, why)
            } else {
                (id, why)
            }
        }));
    }
    for repair in selected {
        match write_repair(tree, &repair, &today, &identity.attestation) {
            Ok(()) => applied.push(repair),
            Err(e) => failed.push((repair.record.clone(), e)),
        }
    }

    let mut report = build_fix_report(
        detected.population,
        applied,
        failed,
        Some(identity),
        true,
        detected.notices,
    );
    report.failure_action = unmatched_action(&report, false);
    Ok(emit(&report))
}

/// Writes one repair into its record; the error is the failure's message.
fn write_repair(
    tree: &Tree<'_>,
    repair: &Repair,
    today: &str,
    attestation: &Attestation,
) -> Result<(), String> {
    let (repo_root, config) = (tree.repo_root, tree.config);
    let full_path = repo_root.join(&repair.record);
    // Re-read from disk right before writing (RFC-0008 §4's
    // re-verify-before-write): apply_repair itself fails if the current
    // value it was told to replace is no longer there, which is exactly
    // the case a concurrent edit since detect ran would produce.
    let fresh_content =
        urzua_io::read_to_string(&full_path).map_err(|e| format!("could not re-read: {e}"))?;
    let record_type = tree
        .records
        .iter()
        .find(|r| r.path == repair.record)
        .map(|r| r.record_type.as_str());
    if let Some(refusal) = authority_refusal(config, record_type, repair) {
        return Err(refusal);
    }
    if let Some(refusal) = urzua_core::authority::path_gate_refusal(
        config.authority.as_ref(),
        &repair.record,
        Some(attestation),
    ) {
        return Err(refusal);
    }
    let log_id = record_type
        .map(|t| config.revision_log_id(t))
        .unwrap_or_default();
    let log_shape = record_type
        .map(|t| config.revision_log_shape(t))
        .unwrap_or_default();
    let log_required = record_type.is_none_or(|t| config.revision_log_required(t));
    let new_content = urzua_core::fix::apply_repair(
        &fresh_content,
        repair,
        today,
        attestation,
        &log_id,
        &log_shape,
        log_required,
    )?;
    urzua_io::write_atomic_in(repo_root, &full_path, &new_content)
        .map_err(|e| format!("could not write: {e}"))
}

/// The refusal for a repair that would write a status an `authority` gate
/// names: that is a decider's, never computed from evidence and written
/// (`ADR-70` amendment, `ADR-89` section 4).
fn authority_refusal(
    config: &Config,
    record_type: Option<&str>,
    repair: &Repair,
) -> Option<String> {
    let (t, authority) = (record_type?, config.authority.as_ref()?);
    let status_field =
        urzua_core::rules::relation_field_name(config, t, urzua_core::config::RelationRole::Status);
    let gated = authority
        .status_gates(t, &repair.computed_value)
        .next()
        .is_some();
    (repair.field == status_field && gated).then(|| {
        format!(
            "refused: '{}' is a {status_field} an authority gate names, so only a decider sets it and fix never writes it",
            repair.computed_value
        )
    })
}

/// The `--reason` of an attributed write: required (and said so with
/// `required_message`) when `required`, always one line without `|` because it
/// is written into a revision-log table row. Shared by `fix --rebaseline` and
/// `reverify`.
pub(crate) fn validate_reason(
    required: bool,
    reason: Option<&str>,
    required_message: &str,
) -> Result<String, String> {
    match (required, reason.map(str::trim)) {
        (true, None | Some("")) => Err(required_message.to_string()),
        (_, Some(r)) if r.contains('|') || r.contains(['\n', '\r']) => Err(
            "--reason must be one line without '|' (it is written into a revision-log table row)"
                .to_string(),
        ),
        (_, r) => Ok(r.unwrap_or_default().to_string()),
    }
}

/// The info notice that says how many lines a declared back-pointer
/// `ignore_marker` kept out of the evidence a command read (`ADR-80`), or none
/// when no line was excused.
pub(crate) fn excused_evidence_notice(
    evidence: &urzua_core::rules::BackPointerEvidence,
) -> Option<urzua_core::report::Notice> {
    let n = evidence.excused_lines;
    (n > 0).then(|| urzua_core::report::Notice {
        severity: urzua_core::report::NoticeSeverity::Info,
        subject: urzua_core::rules::RULE_EMBODIMENT_BACK_POINTER_RESOLUTION.to_string(),
        message: format!(
            "ignore_marker -- {n} line{} excused from back-pointer evidence; a line carrying the declared marker is not counted as evidence",
            if n == 1 { "" } else { "s" }
        ),
        detail: None,
    })
}

/// `notices` with the excused-evidence notice (`excused_evidence_notice`) added.
fn with_excused_notice(
    mut notices: Vec<Notice>,
    evidence: &urzua_core::rules::BackPointerEvidence,
) -> Vec<Notice> {
    notices.extend(excused_evidence_notice(evidence));
    notices
}

/// What the back-pointer scan finds in the tree, for the delivery tiers.
pub(crate) fn back_pointer_evidence(
    repo_root: &std::path::Path,
    discovered: &urzua_io::DiscoveredFiles,
    config: &urzua_core::config::Config,
    records: &[urzua_core::record::Record],
) -> Result<urzua_core::rules::BackPointerEvidence, String> {
    Ok(
        match crate::discovery::read_back_pointer_sources(repo_root, discovered, config, None)? {
            Some(sources) => {
                let (index, _) = urzua_core::rules::build_index_reporting_collisions(records);
                urzua_core::rules::back_pointer_evidence(
                    &sources.files,
                    &sources.back_pointer_paths,
                    &sources.test_paths,
                    config,
                    &index,
                )
            }
            None => Default::default(),
        },
    )
}

/// The report's `failed` list from `(record, error)` pairs.
pub(crate) fn into_failures(failed: Vec<(PathBuf, String)>) -> Vec<FixFailure> {
    failed
        .into_iter()
        .map(|(record, error)| FixFailure { record, error })
        .collect()
}

/// The notice for a replaced `--by`, when the attestation carries one.
pub(crate) fn identity_notices(identity: Option<&ResolvedAttestation>) -> Vec<Notice> {
    identity
        .and_then(|i| i.warning.clone())
        .into_iter()
        .map(|message| Notice {
            severity: NoticeSeverity::Warning,
            subject: NOTICE_IDENTITY.to_string(),
            message,
            detail: None,
        })
        .collect()
}

/// The identity an apply writes under: the attestation the revision rows
/// carry, the report's account of it, and the notice for a replaced `--by`.
pub(crate) struct ResolvedAttestation {
    pub(crate) attestation: urzua_core::fix::Attestation,
    pub(crate) report: urzua_core::report::AttestationReport,
    pub(crate) warning: Option<String>,
}

/// Resolve who attests under the configuration's `attestation` (`ADR-89`
/// section 5, `MILE-201`). Runs before the lock and any write, so a refusal
/// (`require_verified` with no `gh` answer) writes nothing.
pub(crate) fn resolve_attestation(
    by: Option<&str>,
    actor: urzua_core::fix::ActorKind,
    repo_root: &std::path::Path,
    config: &urzua_core::config::Config,
) -> Result<ResolvedAttestation, String> {
    use urzua_core::fix::IdentitySource as Source;
    let policy = urzua_io::IdentityPolicy {
        asserted: config.attestation.identity == urzua_core::config::AttestationIdentity::Asserted,
        require_verified: config.attestation.require_verified,
    };
    let resolved = urzua_io::resolve_identity_with(by, repo_root, policy)?;
    // A `gh`-verified identity is a person's login; without `--actor` the row
    // would read as that person's own attestation even when an agent ran it
    // (`ADR-101`: people own decisions). The write is refused, never guessed.
    if resolved.source == urzua_io::IdentitySource::GhVerified
        && actor == urzua_core::fix::ActorKind::Unspecified
    {
        return Err(format!(
            "--actor agent or --actor human is required with --apply when the attesting identity is gh-verified ({}): without it the revision row would read as that person's own attestation even if an agent ran the command",
            resolved.name
        ));
    }
    let source = match resolved.source {
        urzua_io::IdentitySource::GhVerified => Source::GhVerified,
        urzua_io::IdentitySource::Asserted => Source::Asserted,
        urzua_io::IdentitySource::GitConfig => Source::GitConfig,
    };
    let mut attestation = urzua_core::fix::Attestation::new(&resolved.name, source, actor);
    attestation.verified_login = resolved.verified_login.clone();
    let report = urzua_core::report::AttestationReport {
        name: resolved.name,
        source,
        actor,
        replaced_by: resolved.replaced_by,
        verified_login: resolved.verified_login,
    };
    Ok(ResolvedAttestation {
        attestation,
        report,
        warning: resolved.warning,
    })
}

/// The records `PATHS` select: a record whose repo-relative path equals a
/// path or sits under it (a directory). No paths selects every record. Each
/// path that selects nothing comes back as a failure naming it.
fn scope_records(
    repo_root: &std::path::Path,
    paths: &[PathBuf],
    records: &[urzua_core::record::Record],
) -> (Vec<urzua_core::record::Record>, Vec<(PathBuf, String)>) {
    if paths.is_empty() {
        return (records.to_vec(), Vec::new());
    }
    let mut unmatched = Vec::new();
    let mut scopes = Vec::new();
    for p in paths {
        match crate::discovery::relative_to_root(repo_root, p) {
            Ok(rel) => scopes.push((p.clone(), rel)),
            Err(e) => unmatched.push((p.clone(), e)),
        }
    }
    for (given, rel) in &scopes {
        if !records.iter().any(|r| r.path.starts_with(rel)) {
            unmatched.push((
                given.clone(),
                format!(
                    "path '{}' matched no record (a path is a record file or a directory holding records)",
                    given.display()
                ),
            ));
        }
    }
    let selected = records
        .iter()
        .filter(|r| scopes.iter().any(|(_, rel)| r.path.starts_with(rel)))
        .cloned()
        .collect();
    (selected, unmatched)
}

/// `ran_apply` matters because the two modes disagree on what
/// `population.examined() == 0` should mean for the exit code: detect mode
/// treats it as `NotRun` (exit 2, nothing to report on); apply mode's exit
/// code was always keyed only on `failed.is_empty()`, independent of the
/// count -- an empty/undiscovered corpus with nothing to apply and nothing
/// to fail on exits 0, not 2, matching the pre-existing behavior this
/// refactor must not silently change.
fn build_fix_report(
    population: Population,
    repairs: Vec<Repair>,
    failed: Vec<(PathBuf, String)>,
    identity: Option<ResolvedAttestation>,
    ran_apply: bool,
    extra_notices: Vec<Notice>,
) -> FixReport {
    build_report(ReportParts {
        population,
        repairs,
        rebaselines: Vec::new(),
        failed_pins: Vec::new(),
        failed,
        identity,
        ran_apply,
        extra_notices,
    })
}

/// Everything a `fix` report is made of.
struct ReportParts {
    population: Population,
    repairs: Vec<Repair>,
    rebaselines: Vec<Rebaseline>,
    failed_pins: Vec<FailedPin>,
    failed: Vec<(PathBuf, String)>,
    identity: Option<ResolvedAttestation>,
    ran_apply: bool,
    extra_notices: Vec<Notice>,
}

fn build_report(parts: ReportParts) -> FixReport {
    let ReportParts {
        population,
        repairs,
        rebaselines,
        failed_pins,
        failed,
        identity,
        ran_apply,
        extra_notices,
    } = parts;
    // An inverse repair is found from the reciprocity rules, not from this
    // population, so a run that found one ran.
    let status =
        if population.examined() == 0 && !ran_apply && failed.is_empty() && repairs.is_empty() {
            FixStatus::NotRun
        } else if !failed.is_empty() || !failed_pins.is_empty() {
            FixStatus::PartialFailure
        } else if repairs.is_empty() && rebaselines.is_empty() {
            FixStatus::Ok
        } else if ran_apply {
            FixStatus::Applied
        } else {
            FixStatus::RepairsAvailable
        };

    FixReport {
        as_of: crate::as_of(),
        status,
        population,
        repairs,
        rebaselines,
        failed_pins,
        failed: into_failures(failed),
        identity: identity.as_ref().map(|i| i.report.clone()),
        notices: identity_notices(identity.as_ref())
            .into_iter()
            .chain(extra_notices)
            .collect(),
        failure_action: None,
        revision_log_base: None,
    }
}

/// An `--ids` entry that names none of `items` as a failure naming it, saying
/// `unmatched_reason`. The selector is matched against a record's
/// repo-relative path, so a typo or a record id (`ADR-1`) is reported, not read
/// as "checked, nothing to do".
fn missing_ids<T>(
    items: &[T],
    key: impl Fn(&T) -> String,
    ids: &[String],
    unmatched_reason: &str,
) -> Vec<(PathBuf, String)> {
    ids.iter()
        .filter(|id| !items.iter().any(|i| key(i) == **id))
        .map(|id| {
            (
                PathBuf::from(id),
                format!("--ids entry '{id}' {unmatched_reason}"),
            )
        })
        .collect()
}

/// The dry-run counterpart of `--apply`'s `--ids` selection: keep only the
/// entries an `--ids` value names, and report an `--ids` value that named none
/// as a failure, as `--apply` does. No `--ids` keeps everything.
fn narrow_to_ids<T>(
    items: Vec<T>,
    key: impl Fn(&T) -> String,
    ids: &[String],
    mut failed: Vec<(PathBuf, String)>,
    unmatched_reason: &str,
) -> (Vec<T>, Vec<(PathBuf, String)>) {
    if ids.is_empty() {
        return (items, failed);
    }
    failed.extend(missing_ids(&items, &key, ids, unmatched_reason));
    let kept = items
        .into_iter()
        .filter(|i| ids.contains(&key(i)))
        .collect();
    (kept, failed)
}

const REBASELINE_UNMATCHED: &str = "matched no record with a stale @sha256: pin (an entry is a record's repo-relative path; only pinned locators are re-baselined)";

/// What `fix --rebaseline` reads and selects by.
struct RebaselineArgs<'a> {
    repo_root: &'a Path,
    config: &'a Config,
    records: &'a [Record],
    scoped: &'a [Record],
    unmatched: Vec<(PathBuf, String)>,
    apply: bool,
    ids: &'a [String],
    force: bool,
    by: Option<&'a str>,
    actor: urzua_core::fix::ActorKind,
    reason: &'a str,
    after_lock: &'a dyn Fn(),
    history: &'a LogHistory<'a>,
}

/// What the re-baseline detect pass found.
struct RebaselineScan {
    population: Population,
    found: Vec<Rebaseline>,
    failed_pins: Vec<FailedPin>,
}

// Implements: ADR-67 (attributed re-baselining of a pin)
/// `urzua fix --rebaseline` (`MILE-181`): detect lists the records whose
/// pinned evidence changed; apply re-pins the chosen ones. Selection, identity,
/// lock and re-read-before-write are exactly Tier 1 apply's, so the two modes
/// share one set of gates. A record is the selector (`--ids` takes its
/// repo-relative path), and all of its stale pins move together.
fn run_rebaseline(args: RebaselineArgs<'_>) -> ExitCode {
    rebaseline_checked(args).unwrap_or_else(|e| emit(&CouldNotRun::from_failure(e)))
}

fn rebaseline_checked(mut args: RebaselineArgs<'_>) -> Result<ExitCode, Refusal> {
    let (repo_root, config) = (args.repo_root, args.config);
    // The pin hashes written come from this detect pass, so for `--apply` the
    // lock is taken first: evidence edited between an earlier detect and the
    // lock would otherwise be hashed stale and attested as current.
    let identity = if args.apply {
        Some(resolve_attestation(args.by, args.actor, repo_root, config).map_err(usage_of)?)
    } else {
        None
    };
    let _lock = if args.apply {
        Some(urzua_io::FixLock::acquire(repo_root).map_err(environment_of)?)
    } else {
        None
    };
    (args.after_lock)();
    let texts = crate::file_texts::FileTexts::new(repo_root.to_path_buf(), config);
    let read = |locator: &urzua_core::locator::Locator| {
        crate::pins::read_pin(repo_root, config, &texts, locator)
    };
    let (population, found, failed_pins) =
        urzua_core::fix::detect_rebaselines(args.scoped, config, &read);
    let scan = RebaselineScan {
        population,
        found,
        failed_pins,
    };
    let unmatched = std::mem::take(&mut args.unmatched);
    let Some(identity) = identity else {
        let (found, mut unmatched) = narrow_to_ids(
            scan.found,
            |r| r.record.display().to_string(),
            args.ids,
            unmatched,
            REBASELINE_UNMATCHED,
        );
        let (found, failure_action) = plan_rebaseline_logs(&args, found, &mut unmatched);
        let created = found.iter().any(|r| r.creates_revision_log);
        let mut report = build_report(ReportParts {
            population: scan.population,
            repairs: Vec::new(),
            rebaselines: found,
            failed_pins: scan.failed_pins,
            failed: unmatched,
            identity: None,
            ran_apply: false,
            extra_notices: super::fix_conflicts::unmerged_records_notice(repo_root, config)
                .into_iter()
                .chain(args.history.notice(created))
                .collect(),
        });
        report.failure_action = failure_action.or_else(|| unmatched_action(&report, true));
        report.revision_log_base = args.history.report(created);
        return Ok(emit(&report));
    };
    Ok(apply_rebaselines(&args, identity, scan, unmatched))
}

/// `fix --rebaseline --apply`: re-pin the selected records and report what
/// was applied and what failed.
fn apply_rebaselines(
    args: &RebaselineArgs<'_>,
    identity: ResolvedAttestation,
    scan: RebaselineScan,
    unmatched: Vec<(PathBuf, String)>,
) -> ExitCode {
    let today = urzua_io::today();
    let mut failed = unmatched;
    if !args.force {
        failed.extend(missing_ids(
            &scan.found,
            |r| r.record.display().to_string(),
            args.ids,
            REBASELINE_UNMATCHED,
        ));
    }
    let selected: Vec<Rebaseline> = scan
        .found
        .into_iter()
        .filter(|r| args.force || args.ids.contains(&r.record.display().to_string()))
        .collect();
    let (selected, failure_action) = plan_rebaseline_logs(args, selected, &mut failed);
    let mut applied = Vec::new();
    for rb in selected {
        match write_rebaseline(args, &rb, &today, &identity.attestation) {
            Ok(created) => applied.push(Rebaseline {
                creates_revision_log: created,
                ..rb
            }),
            Err(e) => failed.push((rb.record.clone(), e)),
        }
    }
    let created = applied.iter().any(|r| r.creates_revision_log);
    let mut report = build_report(ReportParts {
        population: scan.population,
        repairs: Vec::new(),
        rebaselines: applied,
        failed_pins: scan.failed_pins,
        failed,
        identity: Some(identity),
        ran_apply: true,
        extra_notices: args.history.notice(created).into_iter().collect(),
    });
    report.failure_action = failure_action.or_else(|| unmatched_action(&report, true));
    report.revision_log_base = args.history.report(created);
    emit(&report)
}

/// Re-pins one record on disk, creating its revision log when it has none;
/// the error is the failure's message.
fn write_rebaseline(
    args: &RebaselineArgs<'_>,
    rb: &Rebaseline,
    today: &str,
    attestation: &Attestation,
) -> Result<bool, String> {
    if let Some(refusal) = urzua_core::authority::path_gate_refusal(
        args.config.authority.as_ref(),
        &rb.record,
        Some(attestation),
    ) {
        return Err(refusal);
    }
    let full_path = args.repo_root.join(&rb.record);
    let fresh =
        urzua_io::read_to_string(&full_path).map_err(|e| format!("could not re-read: {e}"))?;
    let record_type = record_type_of(args.records, &rb.record);
    let (fresh, created) = with_evidence_log(
        args.history,
        args.config,
        record_type,
        &rb.record,
        &fresh,
        "re-baseline",
    )?;
    let log_id = record_type
        .map(|t| args.config.revision_log_id(t))
        .unwrap_or_default();
    let log_shape = record_type
        .map(|t| args.config.revision_log_shape(t))
        .unwrap_or_default();
    let reason = if created {
        format!("{} {}", args.reason, args.history.row_note())
    } else {
        args.reason.to_string()
    };
    let new = urzua_core::fix::apply_rebaseline(
        &fresh,
        rb,
        today,
        attestation,
        &reason,
        &log_id,
        &log_shape,
    )?;
    urzua_io::write_atomic_in(args.repo_root, &full_path, &new)
        .map_err(|e| format!("could not write: {e}"))?;
    Ok(created)
}

fn record_type_of<'a>(records: &'a [Record], path: &Path) -> Option<&'a str> {
    records
        .iter()
        .find(|r| r.path == path)
        .map(|r| r.record_type.as_str())
}

/// Marks each listed re-pin that would create its record's revision log, and
/// moves one that is refused into `failed`, returning the command that clears
/// the first refusal that has one.
fn plan_rebaseline_logs(
    args: &RebaselineArgs<'_>,
    found: Vec<Rebaseline>,
    failed: &mut Vec<(PathBuf, String)>,
) -> (Vec<Rebaseline>, Option<NextAction>) {
    let mut kept = Vec::new();
    let mut action = None;
    for mut rb in found {
        let content =
            urzua_io::read_to_string(&args.repo_root.join(&rb.record)).unwrap_or_default();
        let record_type = record_type_of(args.records, &rb.record);
        match evidence_log(
            args.history,
            args.config,
            record_type,
            &rb.record,
            &content,
            "re-baseline",
        ) {
            EvidenceLog::Present => kept.push(rb),
            EvidenceLog::Create(_) => {
                rb.creates_revision_log = true;
                kept.push(rb);
            }
            EvidenceLog::Refused(error, next) => {
                if action.is_none() {
                    action = next;
                }
                failed.push((rb.record, error));
            }
        }
    }
    (kept, action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Session, Workspace};

    fn git(dir: &std::path::Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .status()
            .expect("git should run");
        assert!(status.success(), "git {args:?} failed");
    }

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The evidence is hashed under the lock: a file edited after the
    /// re-baseline was started but before the lock was held is pinned at the
    /// text it has then, not the text an earlier read saw.
    #[test]
    fn rebaseline_apply_hashes_the_evidence_as_it_is_under_the_lock() {
        let v1 = "fn a() {}\n";
        let v2 = "fn a() { let _ = 1; }\n";
        let v3 = "fn a() { let _ = 3; }\n";
        let dir = Scratch(
            std::env::temp_dir().join(format!("urzua-fix-lock-race-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir.0);
        std::fs::create_dir_all(dir.0.join("docs/adr")).unwrap();
        std::fs::create_dir_all(dir.0.join("src")).unwrap();
        std::fs::create_dir_all(dir.0.join(".urzua")).unwrap();
        git(&dir.0, &["init", "-q"]);
        git(&dir.0, &["config", "user.email", "t@example.com"]);
        git(&dir.0, &["config", "user.name", "t"]);
        std::fs::write(
            dir.0.join(".urzua/config.yaml"),
            "schema_version: 2\nrules: {embodiment.consistency: error}\n\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: []\n",
        )
        .unwrap();
        let record = format!(
            "---\nEmbodiment: Implemented\nRealized-by: 'code:src/a.rs@sha256:{}'\n---\n# ADR-1: T\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n",
            urzua_io::sha256_hex_of_str(v1)
        );
        std::fs::write(dir.0.join("docs/adr/ADR-1-a.md"), record).unwrap();
        std::fs::write(dir.0.join("src/a.rs"), v1).unwrap();
        git(&dir.0, &["add", "-A"]);
        git(&dir.0, &["commit", "-q", "-m", "fixture"]);
        std::fs::write(dir.0.join("src/a.rs"), v2).unwrap();
        git(&dir.0, &["commit", "-qam", "edit"]);

        let root = dir.0.canonicalize().unwrap();
        let config_path = root.join(".urzua/config.yaml");
        let config = crate::discovery::load_config(&config_path).unwrap();
        let session = Session::load(
            Workspace {
                repo_root: root.clone(),
                config_path,
                config,
            },
            |_, _, _| Ok(()),
        )
        .unwrap();
        let evidence = root.join("src/a.rs");
        run_rebaseline(RebaselineArgs {
            repo_root: &root,
            config: &session.config,
            records: &session.records,
            scoped: &session.records,
            unmatched: Vec::new(),
            apply: true,
            ids: &[],
            force: true,
            by: Some("ana"),
            actor: urzua_core::fix::ActorKind::Agent,
            reason: "checked",
            after_lock: &|| std::fs::write(&evidence, v3).unwrap(),
            history: &LogHistory::resolve(&root, None).unwrap(),
        });
        let written = std::fs::read_to_string(root.join("docs/adr/ADR-1-a.md")).unwrap();
        assert!(
            written.contains(&format!("@sha256:{}", urzua_io::sha256_hex_of_str(v3))),
            "{written}"
        );
        assert!(
            !written.contains(&urzua_io::sha256_hex_of_str(v2)),
            "{written}"
        );
    }
}
