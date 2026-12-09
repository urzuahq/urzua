//! `urzua explain` (SPEC-13): "which decisions govern this file" -- every
//! record whose `Realized-by` names `path` as evidence (ADR-0024). Given
//! `path#scope` it also resolves the scope and prints the span and its hash,
//! the authoring route for a scoped pin (ADR-74).
//!
//! `urzua explain --rule <rule-id>` is the other mode (`ADR-96` amendment of
//! 2026-11-07): what one rule is, as data, read from the same rule table
//! `urzua rules` prints. It is a flag and not a second positional form because
//! a path and a rule id cannot be told apart by their spelling: `status.x` is a
//! legal file name and a rule id may be a path.

use std::path::PathBuf;
use std::process::ExitCode;

use urzua_core::config::LocatorKind;
use urzua_core::harness::nearest_name;
use urzua_core::locator::{self, FileText};
use urzua_core::report::FailingAs;
use urzua_core::report::FailureKind;
use urzua_core::report::{
    CoverageExplanation, ExplainReport, FindingSeverity, Notice, NoticeSeverity, Report,
    ReportStatus, ScopeExplanation,
};
use urzua_core::rules::{rule_def, RULE_TABLE};

use super::rules::RuleFacts;

use crate::emit;
use crate::session::{emit_or_not_run, Session};
use urzua_core::report::Failure;

pub fn run(config_path: Option<PathBuf>, path: Option<String>, rule: Option<String>) -> ExitCode {
    match (path, rule) {
        (Some(path), None) => emit_or_not_run(build(config_path, path).map(|report| emit(&report))),
        (None, Some(rule)) => emit_or_not_run(run_rule(config_path, &rule)),
        // clap rejects both and neither before this is reached.
        _ => emit_or_not_run(Err(Failure::usage("give a path, or --rule <rule-id>"))),
    }
}

/// One rule as `explain --rule` prints it: what `urzua rules` prints for it,
/// plus what this repository's configuration does with it.
#[derive(serde::Serialize)]
struct RuleExplanation {
    #[serde(flatten)]
    facts: RuleFacts,
    /// The level this repository sets; `off` when its configuration does not
    /// name the rule.
    level: &'static str,
    /// The strictest floor among the rule's variants: no level lowers a
    /// finding below it (`ADR-96`). Omitted when no variant has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    severity_floor: Option<FindingSeverity>,
    /// `false` when at least one variant cannot be waived by a rule-level
    /// waiver; the variants say which.
    waivable: bool,
    /// Every option the rule accepts, with the value this repository sets, or
    /// `null` when it sets none.
    options: serde_json::Map<String, serde_json::Value>,
    /// The record types this repository's `types:` narrows the rule to;
    /// omitted when it sets none, and the rule judges every type.
    #[serde(skip_serializing_if = "Option::is_none")]
    types: Option<Vec<String>>,
}

#[derive(serde::Serialize)]
struct ExplainRuleReport {
    status: ReportStatus,
    rule: RuleExplanation,
}

impl Report for ExplainRuleReport {
    fn notices(&self) -> &[Notice] {
        &[]
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

fn run_rule(config_path: Option<PathBuf>, id: &str) -> Result<ExitCode, Failure> {
    let Some(def) = rule_def(id) else {
        let Some(valid) = nearest_name(id, RULE_TABLE.iter().map(|d| d.id)) else {
            return Err(Failure::usage(format!(
                "'{id}' is not a rule this build ships (`urzua rules` lists them)"
            )));
        };
        return Err(Failure::with_next(
            FailureKind::Usage,
            format!(
                "'{id}' is not a rule this build ships; did you mean '{valid}'? (`urzua rules` lists them)"
            ),
            urzua_core::report::NextAction::runs_as_printed(
                ["urzua", "explain", "--rule", valid],
                format!("explains '{valid}', the shipped rule nearest '{id}'"),
            ),
        ));
    };
    let Session { config, .. } = Session::open(config_path)?;
    let setting = config.rules.get(def.id);
    let configured = setting
        .and_then(|s| serde_json::to_value(s).ok())
        .and_then(|v| match v {
            serde_json::Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default();
    let options = def
        .options
        .iter()
        .map(|name| {
            (
                (*name).to_string(),
                configured
                    .get(*name)
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
        })
        .collect();
    let facts = RuleFacts::of(def);
    let severity_floor = def
        .actions
        .iter()
        .filter_map(|a| a.severity_floor)
        .max_by_key(|f| f.rank());
    let waivable = def.actions.iter().all(|a| a.waivable);
    Ok(emit(&ExplainRuleReport {
        status: ReportStatus::Ok,
        rule: RuleExplanation {
            facts,
            level: urzua_core::rules::effective_level(&config, def.id).as_str(),
            severity_floor,
            waivable,
            options,
            types: setting.and_then(|s| s.types.clone()),
        },
    }))
}

/// The report `urzua explain <path>` prints, also built by the MCP server.
pub(crate) fn build(config_path: Option<PathBuf>, path: String) -> Result<ExplainReport, Failure> {
    let Session {
        config,
        records,
        repo_root,
        discovered,
        ..
    } = Session::open(config_path)?;
    let path = record_id_path(&records, &repo_root, path);
    let parsed = locator::parse_locator(&path)
        .map_err(|e| format!("'{path}': {e}"))
        .failing(urzua_core::report::FailureKind::Usage)?;
    if parsed.anchor.is_some() {
        return Err(Failure::usage(format!(
            "'{path}' carries an anchor; give `path` or `path#scope`, the pin is printed for you"
        )));
    }
    crate::file_texts::FileTexts::new(repo_root.clone(), &config)
        .confined(&parsed.path)
        .map_err(|e| format!("'{path}': {e}"))
        .failing(urzua_core::report::FailureKind::Usage)?;
    let governing_records = urzua_core::graph::explain(&records, &parsed.path, &config);
    let (population, notice) = urzua_core::graph::read_population(&records, &config, "explain");
    let mut notices: Vec<Notice> = notice.into_iter().collect();
    let (scope, coverage) = match &parsed.scope {
        None => (
            None,
            explain_coverage(
                &repo_root,
                &config,
                &parsed,
                governing_records.is_empty(),
                &mut notices,
            )
            .failing(urzua_core::report::FailureKind::Environment)?,
        ),
        Some(scope) => (
            Some(
                explain_scope(&repo_root, &config, &parsed, scope)
                    .failing(urzua_core::report::FailureKind::Usage)?,
            ),
            None,
        ),
    };

    // A path that names no file or directory, matches no glob and that no record
    // cites is a typo or a rule id, not an ungoverned file. A deleted file that
    // a record still cites stays a legitimate query.
    if governing_records.is_empty()
        && scope.is_none()
        && coverage.is_none()
        && notices.is_empty()
        && !repo_root.join(&parsed.path).exists()
    {
        let hint = if rule_def(&parsed.path).is_some() {
            format!(
                "; '{}' is a rule id, use `urzua explain --rule {}`",
                parsed.path, parsed.path
            )
        } else {
            String::new()
        };
        return Err(Failure::usage(format!(
            "'{}' is not a file or directory in this repository and no record cites it as evidence{hint}",
            parsed.path
        )));
    }

    let evidenced_by = (parsed.scope.is_none())
        .then(|| {
            evidenced_by(
                &repo_root,
                &discovered,
                &config,
                &records,
                &parsed.path,
                &mut notices,
            )
        })
        .flatten();

    Ok(ExplainReport {
        status: ReportStatus::Ok,
        record_id: name_id_config_record_id(&config, &records, &parsed),
        path: parsed.path.clone(),
        governing_records,
        scope,
        coverage,
        evidenced_by,
        population,
        notices,
    })
}

/// The id of the record at `parsed`, reported only where a type declares name
/// ids (`ADR-112`), so a configuration that does not explains as it did.
fn name_id_config_record_id(
    config: &urzua_core::config::Config,
    records: &[urzua_core::record::Record],
    parsed: &locator::Locator,
) -> Option<String> {
    if parsed.scope.is_some() || config.name_id_prefixes().is_empty() {
        return None;
    }
    records
        .iter()
        .find(|r| r.path == std::path::Path::new(&parsed.path))
        .and_then(urzua_core::rules::record_id)
}

/// The record at `path`'s citing evidence; `None` when `path` is no record. An
/// unreadable `Verifies:` source is a warning, so `Realized-by` is still listed.
fn evidenced_by(
    repo_root: &std::path::Path,
    discovered: &urzua_io::DiscoveredFiles,
    config: &urzua_core::config::Config,
    records: &[urzua_core::record::Record],
    path: &str,
    notices: &mut Vec<Notice>,
) -> Option<Vec<urzua_core::rules::EvidenceEntry>> {
    let record = records
        .iter()
        .find(|r| r.path == std::path::Path::new(path))?;
    let back_pointed = match crate::commands::fix::back_pointer_evidence(
        repo_root, discovered, config, records,
    ) {
        Ok(evidence) => evidence,
        Err(e) => {
            notices.push(Notice::new(
                    NoticeSeverity::Warning,
                    "explain.evidenced-by",
                    format!("the `Verifies:` comments could not be read, so `evidenced_by` lists `Realized-by` locators only: {e}"),
                ));
            Default::default()
        }
    };
    Some(urzua_core::rules::evidenced_by(
        record,
        config,
        &back_pointed,
    ))
}

/// A record id (`ADR-12`) names its record's file, as `urzua graph` and the
/// pointer fields resolve one; a path that exists in the tree always wins, so
/// a file spelled like an id is still explained as a file.
fn record_id_path(
    records: &[urzua_core::record::Record],
    repo_root: &std::path::Path,
    arg: String,
) -> String {
    if repo_root.join(&arg).exists() {
        return arg;
    }
    let (index, _) = urzua_core::rules::build_index_reporting_collisions(records);
    index
        .get(&urzua_core::values::RecordId::new(&arg))
        .map_or(arg, |r| r.path.to_string_lossy().into_owned())
}

// BUG-176: explain shows the files a directory or glob pin covers
/// The files a directory or glob argument covers and the pin over them. A file
/// argument, or a path that names nothing, has no coverage (the old query). A
/// kind the config does not accept is said so in a notice rather than shown, so
/// the output never offers a pin the check would reject.
fn explain_coverage(
    repo_root: &std::path::Path,
    config: &urzua_core::config::Config,
    parsed: &locator::Locator,
    uncited: bool,
    notices: &mut Vec<Notice>,
) -> Result<Option<CoverageExplanation>, String> {
    use urzua_core::rules::{LocatorExistsOpts, RULE_EMBODIMENT_LOCATOR_EXISTS};
    let texts = crate::file_texts::FileTexts::new(repo_root.to_path_buf(), config);
    let located = texts
        .locator_files(&parsed.path)
        .map_err(|e| format!("'{}': the glob {e}", parsed.path))?;
    let Some(kind) = located.kind.filter(|k| *k != LocatorKind::File) else {
        return Ok(None);
    };
    // A glob or directory that matches no tracked file and that no record cites
    // is a typo, whether or not the config accepts its kind.
    if located.files.is_empty() && uncited {
        return Err(format!(
            "'{}' matches no tracked file in the working tree and no record cites it as evidence",
            parsed.path
        ));
    }
    let opts: LocatorExistsOpts = config.rule_opts(RULE_EMBODIMENT_LOCATOR_EXISTS);
    if !opts.locator_kinds.contains(&kind) {
        notices.push(Notice {
            severity: NoticeSeverity::Warning,
            subject: parsed.path.clone(),
            message: format!(
                "'{}' is a {kind} locator and `{RULE_EMBODIMENT_LOCATOR_EXISTS}` does not accept that kind; add `{kind}` to its `locator_kinds` option to cite it in `Realized-by`",
                parsed.path
            ),
            detail: None,
        });
        return Ok(None);
    }
    if located.files.is_empty() {
        return Err(format!(
            "'{}' matches no tracked file in the working tree",
            parsed.path
        ));
    }
    let mut pairs = Vec::new();
    for file in &located.files {
        let hash = urzua_io::sha256_hex_of_file(&repo_root.join(file))
            .ok_or_else(|| format!("'{file}' could not be read"))?;
        pairs.push((file.clone(), hash));
    }
    let sha256 = urzua_io::sha256_hex_of_str(&locator::files_pin_text(&pairs));
    let pin = opts
        .pinnable
        .contains(&kind)
        .then(|| format!("{}@sha256:{sha256}", parsed.path));
    Ok(Some(CoverageExplanation {
        kind: kind.to_string(),
        files: located.files,
        sha256,
        pin,
    }))
}

// Implements: ADR-74 (explain is the authoring route for a scoped pin)
fn explain_scope(
    repo_root: &std::path::Path,
    config: &urzua_core::config::Config,
    parsed: &locator::Locator,
    scope: &locator::Scope,
) -> Result<ScopeExplanation, String> {
    let texts = crate::file_texts::FileTexts::new(repo_root.to_path_buf(), config);
    let text = match &*texts.get(&parsed.path) {
        FileText::Text(t) => t.to_string(),
        FileText::NotUtf8 => {
            return Err(format!(
                "'{}': {}",
                parsed.path,
                locator::ScopeError::NotUtf8
            ))
        }
        FileText::Missing => return Err(format!("'{}' could not be read", parsed.path)),
    };
    let resolver = locator::select_resolver(&config.locator_resolvers, &parsed.path)
        .map_err(|e| format!("'{}': {e}", parsed.display()))?;
    let span = locator::resolve_scope(&text, resolver, scope)
        .map_err(|e| format!("'{}' does not resolve: {e}", parsed.display()))?;
    let pinned = locator::span_text(&text, span);
    let sha256 = urzua_io::sha256_hex_of_str(&pinned);
    Ok(ScopeExplanation {
        scope: scope.to_string(),
        resolver: match scope {
            locator::Scope::Symbol { .. } => resolver.map(|r| r.name.clone()),
            locator::Scope::Range { .. } => None,
        },
        start: span.start,
        end: span.end,
        text: pinned,
        pin: format!("{}@sha256:{sha256}", parsed.display()),
        sha256,
    })
}
