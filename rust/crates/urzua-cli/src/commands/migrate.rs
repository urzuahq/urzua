//! `urzua migrate ids` / `urzua migrate schema --report` / `urzua migrate
//! config` (SPEC-14): three genuinely different operations under one verb --
//! backfilling stable identifiers onto existing records, previewing what a
//! newly-required field would break before it's ever added to config, and
//! rewriting a config from the previous schema version to the current one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::fix::{ActorKind, Attestation, IdentitySource};
use urzua_core::record::Record;
use urzua_core::report::FailingAs;
use urzua_core::report::{
    Failure, MigrateSchemaReport, Notice, NoticeSeverity, Report, ReportStatus,
};

use super::fix::resolve_attestation;
use super::fix_conflicts::read_for_edit;
use crate::checked_write::{Target, Writer};
use crate::discovery::{default_config_path, find_repo_root};
use crate::emit;
use crate::session::{emit_or_not_run, Session};

/// `urzua migrate ids`'s report (SPEC-14).
#[derive(serde::Serialize)]
struct MigrateIdsReport {
    status: MigrateIdsStatus,
    apply: bool,
    missing: Vec<PathBuf>,
    /// Records `--apply` wrote a `Stable-Id` into; `0` on a dry run.
    written: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    results: Vec<MigrateIdsResult>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notices: Vec<Notice>,
}

/// `partial-failure` when any record could not be written, so the report and
/// the exit code agree (as `fix --apply` and `index --apply` do).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum MigrateIdsStatus {
    Ok,
    PartialFailure,
    /// `--apply` had records to write and could write none of them: every one
    /// belongs to a type with no header. Exits 2, so a run that did nothing
    /// is not read as success.
    NotRun,
}

#[derive(serde::Serialize)]
struct MigrateIdsResult {
    record: PathBuf,
    outcome: MigrateIdsOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum MigrateIdsOutcome {
    Applied,
    Skipped,
    Failed,
}

impl Report for MigrateIdsReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    /// Any real write failure exits 1, matching `fix --apply`'s
    /// `PartialFailure` signal for the same shape of outcome. `Skipped` (a
    /// record structurally can't take the field, e.g. no header-shaped
    /// region) is not a write failure and doesn't affect the exit code.
    fn exit_code(&self) -> ExitCode {
        if self.status == MigrateIdsStatus::NotRun {
            return ExitCode::from(2);
        }
        if self
            .results
            .iter()
            .any(|r| r.outcome == MigrateIdsOutcome::Failed)
        {
            ExitCode::from(1)
        } else {
            ExitCode::from(0)
        }
    }
}

/// Backfills a `Stable-Id` header field (ADR-0003/0021) into every record
/// lacking one. Dry-run by default. Never touches the filename or any
/// cross-reference -- the display number stays exactly what it already is.
pub fn run_ids(config_path: Option<PathBuf>, apply: bool) -> ExitCode {
    emit_or_not_run(run_ids_inner(config_path, apply))
}

fn run_ids_inner(config_path: Option<PathBuf>, apply: bool) -> Result<ExitCode, Failure> {
    let Session {
        repo_root,
        config,
        records,
        full_text,
        ..
    } = Session::open(config_path)?;
    let missing: Vec<_> = records
        .iter()
        // Reserved (Header::get_reserved): a record spelling this
        // `stable-id` has made a typo, not declared a second field, and
        // reading it exactly would assign and write a conflicting second id.
        .filter(|r| r.header.get_reserved("Stable-Id").is_none())
        .collect();

    let headerless: Vec<&Record> = missing
        .iter()
        .copied()
        .filter(|r| has_no_header(r, &config))
        .collect();
    let notices = headerless_notice(&headerless, apply).into_iter().collect();

    if missing.is_empty() || !apply {
        return Ok(emit(&MigrateIdsReport {
            status: MigrateIdsStatus::Ok,
            apply,
            missing: missing.into_iter().map(|r| r.path.clone()).collect(),
            written: 0,
            results: Vec::new(),
            notices,
        }));
    }

    // The lock `fix --apply` takes: two writers on one record must not
    // interleave.
    let _lock = urzua_io::FixLock::acquire(&repo_root, "migrate ids --apply")
        .failing(urzua_core::report::FailureKind::Environment)?;
    let missing_paths: Vec<PathBuf> = missing.iter().map(|r| r.path.clone()).collect();
    let results: Vec<MigrateIdsResult> = missing
        .iter()
        .filter_map(|r| backfill_stable_id(r, &config, &full_text, &repo_root))
        .collect();

    let status = if results
        .iter()
        .any(|r| r.outcome == MigrateIdsOutcome::Failed)
    {
        MigrateIdsStatus::PartialFailure
    } else if headerless.len() == missing_paths.len() {
        MigrateIdsStatus::NotRun
    } else {
        MigrateIdsStatus::Ok
    };
    let written = results
        .iter()
        .filter(|r| r.outcome == MigrateIdsOutcome::Applied)
        .count();
    Ok(emit(&MigrateIdsReport {
        status,
        apply,
        missing: missing_paths,
        written,
        results,
        notices,
    }))
}

fn has_no_header(r: &Record, config: &urzua_core::config::Config) -> bool {
    config
        .record_types
        .get(&r.record_type)
        .is_some_and(|t| t.has_no_header())
}

/// Names the records of a `header_shape: none` type, which can never take a
/// `Stable-Id`, so a run over them is not mistaken for one that wrote.
fn headerless_notice(headerless: &[&Record], apply: bool) -> Option<Notice> {
    if headerless.is_empty() {
        return None;
    }
    let mut types: Vec<&str> = headerless.iter().map(|r| r.record_type.as_str()).collect();
    types.sort();
    types.dedup();
    let what = if apply {
        "nothing was written to them"
    } else {
        "`--apply` writes nothing to them"
    };
    Some(Notice::new(
        NoticeSeverity::Warning,
        "migrate-ids".to_string(),
        format!(
            "{} record(s) belong to record type(s) declaring `header_shape: none` ({}), which have no header to hold a `Stable-Id`, so {what}; give the type a header block (`header_shape: yaml-frontmatter`) to backfill ids",
            headerless.len(),
            types.join(", ")
        ),
    ))
}

/// Writes a fresh `Stable-Id` into one record lacking it. `None` when the
/// record's text was not read at session start (nothing to report).
fn backfill_stable_id(
    r: &Record,
    config: &urzua_core::config::Config,
    full_text: &HashMap<PathBuf, String>,
    repo_root: &Path,
) -> Option<MigrateIdsResult> {
    if has_no_header(r, config) {
        return Some(MigrateIdsResult {
            record: r.path.clone(),
            outcome: MigrateIdsOutcome::Skipped,
            error: Some(format!(
                "record type '{}' declares `header_shape: none`: there is no header to hold a `Stable-Id`, so nothing was written",
                r.record_type
            )),
        });
    }
    if r.header.is_unreadable() {
        return Some(MigrateIdsResult {
            record: r.path.clone(),
            outcome: MigrateIdsOutcome::Skipped,
            // A header written in a removed form carries its name here.
            error: Some(
                r.header
                    .parse_error
                    .clone()
                    .unwrap_or_else(|| "no header-shaped region found".to_string()),
            ),
        });
    }
    let content = full_text.get(&r.path)?;

    let id = urzua_id::StableId::generate();
    let failed = |error: String| {
        Some(MigrateIdsResult {
            record: r.path.clone(),
            outcome: MigrateIdsOutcome::Failed,
            error: Some(error),
        })
    };
    // Re-read right before writing (as `fix` does): the id was placed from
    // the text read at session start, and a record edited since would be
    // overwritten by it.
    match read_for_edit(repo_root, &r.path) {
        Ok(on_disk) if on_disk == *content => {}
        Ok(_) => {
            return failed(
                "the record changed since it was read; nothing was written -- run `urzua migrate ids --apply` again"
                    .to_string(),
            )
        }
        Err(e) => return failed(e),
    }
    let form = urzua_core::fix::RecordForm::of(config, &r.record_type);
    let new_content =
        match urzua_core::fix::add_first_field(content, &form, "Stable-Id", id.as_str()) {
            Ok(text) => text,
            Err(e) => return failed(e),
        };
    let writer = Writer::unattested(repo_root, config.authority.as_ref());
    let target = match writer.check(&r.path) {
        Ok(target) => target,
        Err(e) => return failed(e),
    };
    match target.replace(&new_content) {
        Ok(()) => Some(MigrateIdsResult {
            record: r.path.clone(),
            outcome: MigrateIdsOutcome::Applied,
            error: None,
        }),
        Err(e) => failed(e.to_string()),
    }
}

/// A preview of which existing records would newly fail if `field` were
/// added to config's `required_fields` today. Read-only -- never writes,
/// never touches config. `--assist-waivers` and `--apply` are not
/// implemented (SPEC-0001): the former needs a human-authored `Reason` per
/// waiver, the latter needs `urzua fix` to know a field is tool-writable,
/// which almost none are.
pub fn run_schema_report(config_path: Option<PathBuf>, field: String) -> ExitCode {
    emit_or_not_run(run_schema_report_inner(config_path, field))
}

fn run_schema_report_inner(
    config_path: Option<PathBuf>,
    field: String,
) -> Result<ExitCode, Failure> {
    let Session {
        config,
        records,
        repo_root,
        ..
    } = Session::open(config_path)?;
    if records.is_empty() {
        return Err(Failure::environment(
            "no records discovered -- nothing to check",
        ));
    }

    let mut notices = Vec::new();
    let templates = super::check::load_templates(&repo_root, &config, &mut notices)
        .failing(urzua_core::report::FailureKind::Environment)?;
    let (population, would_fail, report_notices) =
        urzua_core::migrate::schema_report(&records, &field, &config, &templates);
    notices.extend(report_notices);

    Ok(emit(&MigrateSchemaReport {
        status: ReportStatus::Ok,
        field,
        population,
        would_fail,
        notices,
    }))
}

/// `urzua migrate config`'s report (SPEC-14).
#[derive(serde::Serialize)]
struct MigrateConfigReport {
    status: ReportStatus,
    /// The config file, repository-relative when it lies inside the repository.
    file: PathBuf,
    outcome: MigrateConfigOutcome,
    /// The `schema_version` the file declared before this run.
    from: u32,
    /// The `schema_version` it declares now.
    to: u32,
    /// Every key the rewrite added, changed, renamed, moved or dropped, in
    /// order. Empty when there was nothing to do.
    changes: Vec<urzua_core::schema_version::Change>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notices: Vec<Notice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum MigrateConfigOutcome {
    Migrated,
    NothingToDo,
}

impl Report for MigrateConfigReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(0)
    }
}

/// Rewrites a config at the previous schema version to the current one, in
/// place, and reports every key it touched (`ADR-77`). A config already at the
/// current version is left alone and reported as nothing to do. A version
/// outside the window is never read further: it is the same structured error
/// `check` gives. The rewrite is checked to load before anything is written, so
/// a file that cannot be upgraded cleanly is left exactly as it was. A path gate
/// the config itself declares over its file is met as `fix --apply` meets one.
pub fn run_config(config_path: Option<PathBuf>, actor: Option<ActorKind>) -> ExitCode {
    emit_or_not_run(run_config_inner(config_path, actor))
}

/// The config file, judged by the gates the config declares. Who runs the
/// command is asked only when a gate would otherwise refuse it.
fn config_target(
    repo_root: &Path,
    path: &Path,
    config: &urzua_core::config::Config,
    actor: Option<ActorKind>,
) -> Result<Target, String> {
    let gates = config.authority.as_ref();
    if let Ok(target) = Writer::unattested(repo_root, gates).check_config(path) {
        return Ok(target);
    }
    let by = match actor {
        Some(actor) => resolve_attestation(None, actor, repo_root, config)?.attestation,
        None => Attestation::new("", IdentitySource::GitConfig, ActorKind::Unspecified),
    };
    Writer::attested(repo_root, gates, &by).check_config(path)
}

fn run_config_inner(
    config_path: Option<PathBuf>,
    actor: Option<ActorKind>,
) -> Result<ExitCode, Failure> {
    let repo_root = find_repo_root(&[]).failing(urzua_core::report::FailureKind::Environment)?;
    let path = config_path.unwrap_or_else(|| default_config_path(&repo_root));
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("could not read config at {}: {e}", path.display()))
        .failing(urzua_core::report::FailureKind::Config)?;
    let content = urzua_core::config::strip_bom(&content).to_string();
    let doc: yaml_serde::Value = yaml_serde::from_str(&content)
        .map_err(|e| format!("could not parse config: {e}"))
        .failing(urzua_core::report::FailureKind::Config)?;
    let found = doc
        .as_mapping()
        .and_then(|m| m.get("schema_version"))
        .and_then(yaml_serde::Value::as_u64)
        .ok_or_else(|| "the config declares no integer `schema_version`".to_string())
        .failing(urzua_core::report::FailureKind::Config)?;
    let file = crate::repo_path::shown(&repo_root, &path);

    let current = urzua_core::config::CURRENT_SCHEMA_VERSION;
    if found == u64::from(current) {
        return Ok(emit(&MigrateConfigReport {
            status: ReportStatus::Ok,
            file,
            outcome: MigrateConfigOutcome::NothingToDo,
            from: current,
            to: current,
            changes: Vec::new(),
            notices: Vec::new(),
        }));
    }
    if found != u64::from(urzua_core::schema_version::OLDEST_SUPPORTED_SCHEMA_VERSION) {
        let v = urzua_core::schema_version::SchemaVersionError::new(found);
        return Err(Failure {
            message: v.to_string(),
            kind: urzua_core::report::FailureKind::Config,
            schema_version: Some(Box::new(v)),
            next: None,
        });
    }

    let migrated = urzua_core::schema_version::migrate_text(&content)
        .failing(urzua_core::report::FailureKind::Config)?;
    // The file is only replaced by text that loads: the same typed parse
    // `check` runs, so a config the upgrade cannot make valid is reported, not
    // written.
    let config = urzua_core::config::parse(&migrated.text).map_err(|e| {
        format!(
            "the upgraded config would not load ({e}); {} is unchanged -- fix that and run `urzua migrate config` again",
            path.display()
        )
    }).failing(urzua_core::report::FailureKind::Config)?;
    config_target(&repo_root, &path, &config, actor)
        .failing(urzua_core::report::FailureKind::Environment)?
        .replace(&migrated.text)
        .map_err(|e| format!("could not write {}: {e}", path.display()))
        .failing(urzua_core::report::FailureKind::Environment)?;
    Ok(emit(&MigrateConfigReport {
        status: ReportStatus::Ok,
        file,
        outcome: MigrateConfigOutcome::Migrated,
        from: urzua_core::schema_version::OLDEST_SUPPORTED_SCHEMA_VERSION,
        to: current,
        changes: migrated.changes,
        notices: Vec::new(),
    }))
}
