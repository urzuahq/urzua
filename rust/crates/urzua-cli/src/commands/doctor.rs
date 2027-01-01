//! `urzua doctor` (SPEC-15): reports on the tool's own configuration and
//! invocation health, not on record content -- `check` validates records;
//! whether *itself* is correctly invoked is a different question with a
//! different failure mode. An unrecognized config key is an error here, not
//! a warning: the alternative is a typo silently disabling a rule.

use std::path::PathBuf;
use std::process::ExitCode;

use urzua_core::report::FailureKind;
use urzua_core::report::{CouldNotRun, NextAction, Notice, NoticeSeverity, Report};

use super::hooks::{self, invokes_urzua, HookState};
use crate::discovery::{find_repo_root, load_config};
use crate::emit;

#[derive(serde::Serialize)]
pub(super) struct DoctorCheck {
    check: String,
    status: DoctorStatus,
    message: String,
    /// The git hook this check is about (`hook-wired` only).
    #[serde(skip_serializing_if = "Option::is_none")]
    layer: Option<String>,
    /// The layer's wiring state, machine-readable (`hook-wired` only).
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<HookState>,
    /// Where the hooks live: `default`, `hooks-path`, `husky` or
    /// `pre-commit-framework` (`hook-wired` only).
    #[serde(skip_serializing_if = "Option::is_none")]
    hook_layout: Option<&'static str>,
    /// The one command that repairs this check, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    fix: Option<String>,
    /// `fix` as its words.
    #[serde(skip_serializing_if = "Option::is_none")]
    fix_argv: Option<Vec<String>>,
}

/// What is wrong with the local git hook layers, as plain messages: the
/// session-start check of the harness reads the same wiring `doctor` does.
pub(crate) fn git_hook_problems(repo_root: &std::path::Path) -> Vec<String> {
    let decl = load_config(&crate::discovery::default_config_path(repo_root))
        .map(|c| c.hooks)
        .unwrap_or_default();
    hook_checks(repo_root, &decl)
        .into_iter()
        .filter(|c| c.status > DoctorStatus::Info)
        .map(|c| c.message)
        .collect()
}

fn hook_checks(
    repo_root: &std::path::Path,
    decl: &urzua_core::config::HooksDecl,
) -> Vec<DoctorCheck> {
    let layout = match hooks::detect(repo_root) {
        Ok(l) => l,
        Err(message) => {
            return hooks::HOOKS
                .iter()
                .map(|layer| DoctorCheck {
                    check: "hook-wired".to_string(),
                    status: DoctorStatus::Error,
                    message: format!("{layer}: {message} -- cannot tell whether the hook is wired"),
                    layer: Some((*layer).to_string()),
                    state: None,
                    hook_layout: None,
                    fix: None,
                    fix_argv: None,
                })
                .collect();
        }
    };
    hooks::report_wiring(repo_root, &layout, decl)
        .into_iter()
        .enumerate()
        .map(|(i, w)| {
            let layer = match &w {
                Ok(w) => w.hook.clone(),
                Err(_) => hooks::HOOKS.get(i).copied().unwrap_or("hook").to_string(),
            };
            let (status, state, message, fix) = match w {
                Err(message) => (DoctorStatus::Error, None, message, None),
                Ok(w) => (
                    if w.state.is_ok() {
                        DoctorStatus::Ok
                    } else {
                        DoctorStatus::Warn
                    },
                    Some(w.state),
                    w.message,
                    w.fix,
                ),
            };
            DoctorCheck {
                check: "hook-wired".to_string(),
                status,
                message,
                layer: Some(layer),
                state,
                hook_layout: Some(layout.kind()),
                fix: fix.as_deref().map(urzua_core::report::shell_command),
                fix_argv: fix,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum DoctorStatus {
    Ok,
    Info,
    Warn,
    Error,
}

#[derive(serde::Serialize)]
struct DoctorReport {
    status: DoctorStatus,
    checks: Vec<DoctorCheck>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notices: Vec<Notice>,
    /// Not serialized -- `run` has three real exit codes (2 = config
    /// missing, 1 = config parse error or any check `Error`, 0 = otherwise),
    /// but `status` alone can't distinguish the first two (both are
    /// `DoctorStatus::Error`). Set explicitly by whichever branch builds the
    /// report, so `exit_code()` never has to (mis)derive it from `status`.
    #[serde(skip)]
    exit_code: u8,
    /// Emitted as the top-level `next_action`.
    #[serde(skip)]
    next: Option<NextAction>,
}

impl Report for DoctorReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(self.exit_code)
    }
    fn next_action(&self) -> Option<NextAction> {
        self.next.clone().or_else(|| {
            self.checks
                .iter()
                .filter(|c| c.status != DoctorStatus::Ok)
                .find_map(|c| {
                    c.fix_argv
                        .clone()
                        .map(|argv| NextAction::runs_as_printed(argv, c.message.clone()))
                })
        })
    }
}

/// The step past a missing config, from what `init` would do here today: a
/// step that sends the user to an `init` that refuses is a loop.
fn missing_config_step(
    repo_root: &std::path::Path,
    config_path: &std::path::Path,
) -> (String, Option<NextAction>) {
    use crate::commands::init::{adopt_outlook, AdoptOutlook, GREENFIELD_ARGV, GREENFIELD_COMMAND};
    let missing = format!("{} does not exist", config_path.display());
    match adopt_outlook(repo_root, config_path) {
        Ok(AdoptOutlook::Proposes(n)) => (
            format!("{missing} -- `urzua init` proposes {n} record type(s) for this corpus; run `urzua init --dry-run` to read the proposal, then `urzua init` to write it"),
            Some(NextAction::runs_as_printed(
                ["urzua", "init"],
                format!("adopt proposes {n} record type(s) for the records found here"),
            )),
        ),
        Ok(AdoptOutlook::NothingToAdopt(why)) => (
            format!("{missing} -- `urzua init` has nothing to adopt here ({why}); run `{GREENFIELD_COMMAND}` to start, or write the config by hand"),
            Some(NextAction::runs_as_printed(
                GREENFIELD_ARGV,
                "no record directory to adopt; greenfield mode writes a config for the types --types names".to_string(),
            )),
        ),
        Ok(AdoptOutlook::Unwritable(why)) => (
            format!("{missing} -- `urzua init` cannot propose a config here: {why}"),
            None,
        ),
        Err(e) => (
            format!("{missing} -- the tracked files could not be listed to see what `urzua init` would propose: {e}"),
            None,
        ),
    }
}

impl DoctorCheck {
    /// A check with no hook layer or state.
    pub(super) fn new(check: &str, status: DoctorStatus, message: String) -> Self {
        DoctorCheck {
            check: check.to_string(),
            status,
            message,
            layer: None,
            state: None,
            hook_layout: None,
            fix: None,
            fix_argv: None,
        }
    }
}

/// Emits one report, JSON, unconditionally (ADR-23) -- BUG-4 was `doctor`
/// printing `[OK]`/`[WARN]`/`[ERROR]` lines instead, the one command that
/// hadn't caught up with every other command's output contract.
pub fn run(config: Option<PathBuf>) -> ExitCode {
    let repo_root = match find_repo_root(&[PathBuf::from(".")]) {
        Ok(root) => root,
        Err(e) => return emit(&CouldNotRun::new(FailureKind::Environment, e)),
    };

    let mut checks = Vec::new();
    // The global `--config`, as every other command reads it: reporting on the
    // default file instead would be a silent no-op.
    let config_path = config.unwrap_or_else(|| crate::discovery::default_config_path(&repo_root));

    if !config_path.exists() {
        let (message, next) = missing_config_step(&repo_root, &config_path);
        checks.push(DoctorCheck::new(
            "config-exists",
            DoctorStatus::Error,
            message,
        ));
        return emit(&DoctorReport {
            status: DoctorStatus::Error,
            checks,
            notices: Vec::new(),
            exit_code: 2,
            next,
        });
    }
    checks.push(DoctorCheck::new(
        "config-exists",
        DoctorStatus::Ok,
        format!("{} exists", config_path.display()),
    ));

    let config = match load_config(&config_path) {
        Ok(c) => {
            checks.push(DoctorCheck::new(
                "config-parses",
                DoctorStatus::Ok,
                // The harness table keeps its unrecognized keys as problems
                // rather than refusing to load (`ADR-89`); `harness-config`
                // below names them, so this line must not deny them.
                match c.harness.as_ref().map_or(0, |h| h.problems.len()) {
                    0 => "config parses (no unrecognized keys)".to_string(),
                    n => format!(
                        "config parses ({n} unrecognized harness {}, named under harness-config)",
                        if n == 1 { "entry" } else { "entries" }
                    ),
                },
            ));
            c
        }
        Err(e) => {
            checks.push(DoctorCheck::new(
                "config-parses",
                DoctorStatus::Error,
                format!("config does not parse: {e}"),
            ));
            return emit(&DoctorReport {
                status: DoctorStatus::Error,
                checks,
                notices: Vec::new(),
                exit_code: 1,
                next: None,
            });
        }
    };

    config_shape_checks(&config, &repo_root, &mut checks);
    let config_text = urzua_io::read_to_string(&config_path).unwrap_or_default();
    declared_value_vocabulary_checks(&config, &config_text, &mut checks);
    template_section_checks(&config, &repo_root, &mut checks);
    checks.push(ci_wired_check(&repo_root));
    super::doctor_pr_identity::pr_author_evidence_checks(&config, &repo_root, &mut checks);
    checks.extend(symlink_refusal_gate_check(
        &config,
        &repo_root,
        &config_path,
    ));

    // Local hook layers (ADR-71, MILE-179). Warn, not error, when absent:
    // a local layer is a convenience and only CI is the guarantee, so a clone
    // without hooks is reported but does not fail doctor. A hook directory
    // that cannot be read is an error: not-knowing is not the same as absent.
    checks.extend(hook_checks(&repo_root, &config.hooks));

    // The agent harness (ADR-89), when the configuration declares one.
    for (level, check, message) in crate::harness::doctor_checks(&repo_root, &config) {
        checks.push(DoctorCheck::new(
            check,
            match level {
                crate::harness::Level::Ok => DoctorStatus::Ok,
                crate::harness::Level::Warn => DoctorStatus::Warn,
            },
            message,
        ));
    }

    let notices = host_required_check_notice(&config).into_iter().collect();
    emit(&report_from(checks, notices))
}

const NOTICE_HOST_REQUIRED_CHECK: &str = "host-required-check";

/// Said wherever a rule can fail the run: `check` exiting 1 stops a merge only
/// if the host requires that check, a setting no file in the repository holds.
fn host_required_check_notice(config: &urzua_core::config::Config) -> Option<Notice> {
    let failing = match config.fail_on {
        urzua_core::config::FailOn::Error => urzua_core::report::FindingSeverity::Error,
        urzua_core::config::FailOn::Warning => urzua_core::report::FindingSeverity::Warning,
    };
    let can_fail = urzua_core::rules::ALL_RULES.iter().any(|id| {
        urzua_core::rules::effective_level(config, id)
            .severity()
            .is_some_and(|s| s.rank() >= failing.rank())
    });
    can_fail.then(|| {
        Notice::new(
            NoticeSeverity::Info,
            NOTICE_HOST_REQUIRED_CHECK,
            "a rule here can fail `urzua check`, which stops a merge only where the host requires that check to pass; that is a setting on the host, which urzua cannot see: https://github.com/urzuahq/urzua/blob/main/docs/reference/ci.md gives the command that reads it on GitHub",
        )
    })
}

/// `identity.record-symlink-escapes` set below its default `error`: whoever
/// can edit the configuration file can lower the refusal in the same pull
/// request that leans on it, so the refusal is only as strong as the gate on
/// that file (`ADR-89`, `MILE-236`). A gate is a path gate under `authority`;
/// a host-side owner of the file is not visible here, which the message says.
fn symlink_refusal_gate_check(
    config: &urzua_core::config::Config,
    repo_root: &std::path::Path,
    config_path: &std::path::Path,
) -> Option<DoctorCheck> {
    let rule = urzua_core::rules::RULE_IDENTITY_RECORD_SYMLINK_ESCAPES;
    let level = urzua_core::rules::effective_level(config, rule);
    if level == urzua_core::config::RuleLevel::Error {
        return None;
    }
    let mut names = crate::repo_path::config_names(repo_root, config_path);
    if names.is_empty() {
        names.push(config_path.to_path_buf());
    }
    let shown = names[0].display();
    // CI's matcher (`diff.decider-required`), not the editor hook's case-folding
    // one: only a gate CI enforces makes lowering the refusal need a decider.
    // A configuration that is a link is changed at either end of it.
    let gated = config.authority.as_ref().is_some_and(|a| {
        names.iter().all(|name| {
            a.gates.iter().filter(|g| g.is_path_gate()).any(|g| {
                g.paths
                    .iter()
                    .any(|e| urzua_core::rules::path_matches_entry(name, e))
            })
        })
    });
    Some(if gated {
        DoctorCheck::new(
            "symlink-refusal-gate",
            DoctorStatus::Ok,
            format!(
                "{rule} is set to {} in {shown}, which a path gate under authority covers, so lowering it needs a decider",
                level.as_str()
            ),
        )
    } else {
        DoctorCheck::new(
            "symlink-refusal-gate",
            DoctorStatus::Warn,
            format!(
                "{rule} is set to {} in {shown}, and no path gate under authority covers that file: anyone who can change it can lower the refusal in the same pull request that moves a record behind a link. Add {shown} to a path gate under authority.gates, or set the rule back to error (a host-side owner of the file, such as a code-owners entry, is not visible to urzua)",
                level.as_str()
            ),
        )
    })
}

/// The report over every check: its status is the worst one, and an error
/// exits 1.
fn report_from(checks: Vec<DoctorCheck>, notices: Vec<Notice>) -> DoctorReport {
    let has_error = checks.iter().any(|c| c.status == DoctorStatus::Error);
    let has_warn = checks.iter().any(|c| c.status == DoctorStatus::Warn);
    let status = if has_error {
        DoctorStatus::Error
    } else if has_warn {
        DoctorStatus::Warn
    } else {
        DoctorStatus::Ok
    };

    DoctorReport {
        status,
        checks,
        notices,
        exit_code: if has_error { 1 } else { 0 },
        next: None,
    }
}

/// The checks on what the configuration declares: record types, enabled
/// rules, and each type's directories and required fields.
fn config_shape_checks(
    config: &urzua_core::config::Config,
    repo_root: &std::path::Path,
    checks: &mut Vec<DoctorCheck>,
) {
    if config.record_types.is_empty() {
        checks.push(DoctorCheck::new(
            "record-types-declared",
            DoctorStatus::Error,
            "no record_types declared -- check will never examine anything".to_string(),
        ));
    }

    // Every rule is opt-in (ADR-53): a config enabling none makes `check`
    // exit 2 not-run, so "healthy" here would be the silent no-op doctor
    // exists to catch.
    let by_declaration = urzua_core::rules::DEFAULT_ON_RULES.iter().any(|d| {
        d.applies.is_some_and(|applies| applies(config))
            && urzua_core::rules::effective_level(config, d.id)
                != urzua_core::config::RuleLevel::Off
    });
    if !by_declaration
        && config
            .rules
            .values()
            .all(|r| r.level == urzua_core::config::RuleLevel::Off)
    {
        checks.push(DoctorCheck::new(
            "rules-enabled",
            DoctorStatus::Error,
            "no rule is enabled under `rules:` -- check will report not-run and examine nothing"
                .to_string(),
        ));
    }

    for name in config.sorted_type_names() {
        let cfg = &config.record_types[name];
        for dir in cfg.all_dirs() {
            if repo_root.join(dir).is_dir() {
                checks.push(DoctorCheck::new(
                    "record-type-dir",
                    DoctorStatus::Ok,
                    format!("record type '{name}' -> {dir} exists"),
                ));
            } else {
                checks.push(DoctorCheck::new(
                    "record-type-dir",
                    DoctorStatus::Error,
                    format!("record type '{name}' declares dir '{dir}', which does not exist"),
                ));
            }
        }
        declared_entry_checks(config, name, cfg, checks);
        checks.extend(superseded_status_suggestion(config, name, cfg));
        checks.extend(unchecked_sections(config, name, cfg));
        if cfg.required_fields.is_empty() {
            checks.push(DoctorCheck::new(
                "record-type-required-fields",
                DoctorStatus::Warn,
                format!(
                    "record type '{name}' has no required_fields -- field.quality and field.pending will never fire for it"
                ),
            ));
        }
    }
}

/// One check per value a type declares for a field (its status values, and
/// each `field_values` entry) that a placeholder or pending vocabulary also
/// reads as a marker. Overlap with the built-in words is `info`: the value is
/// exempt in its own field and still reported in any other. A value the type
/// itself lists under `statuses.placeholders` or `statuses.pending` is `warn`:
/// the explicit list wins and the finding is reported, so the two declarations
/// disagree and one of them is not meant.
fn declared_value_vocabulary_checks(
    config: &urzua_core::config::Config,
    config_text: &str,
    checks: &mut Vec<DoctorCheck>,
) {
    for name in config.sorted_type_names() {
        let type_config = &config.record_types[name];
        let decl = type_config.status_decl();
        let status_field = type_config.relation_field(urzua_core::config::RelationRole::Status);
        let mut declared: Vec<(&str, String, &str)> = decl
            .iter()
            .flat_map(|d| {
                d.values
                    .iter()
                    .map(|v| (status_field, "statuses.values".to_string(), v.as_str()))
            })
            .collect();
        for (field, values) in type_config.field_values.iter().flatten() {
            let key = format!("field_values.{field}");
            declared.extend(
                values
                    .iter()
                    .map(|v| (field.as_str(), key.clone(), v.as_str())),
            );
        }
        for (field, key, value) in declared {
            let matched = urzua_core::field_state::vocabularies_of(value, decl.as_ref());
            if matched.is_empty() {
                continue;
            }
            let at = |k: &str| match config_line(config_text, name, k) {
                Some(n) => format!("`{k}` (line {n})"),
                None => format!("`{k}`"),
            };
            let listed: Vec<&str> = matched
                .iter()
                .filter(|(_, own)| *own)
                .map(|(v, _)| *v)
                .collect();
            let (status, message) = if listed.is_empty() {
                let names: Vec<&str> = matched.iter().map(|(v, _)| *v).collect();
                (
                    DoctorStatus::Info,
                    format!(
                        "record type '{name}' declares '{value}' for field '{field}' in {}, and the built-in {} words also include it -- it is a real value in that field and still reported in any other field",
                        at(&key),
                        names.join(" and ")
                    ),
                )
            } else {
                let lists: Vec<String> = listed
                    .iter()
                    .map(|v| {
                        at(&format!(
                            "statuses.{}",
                            if *v == "placeholder" {
                                "placeholders"
                            } else {
                                "pending"
                            }
                        ))
                    })
                    .collect();
                (
                    DoctorStatus::Warn,
                    format!(
                        "record type '{name}' declares '{value}' for field '{field}' in {} and also lists it in {}; the explicit list wins, so a record holding '{value}' is reported -- remove the declaration that is not meant",
                        at(&key),
                        lists.join(" and ")
                    ),
                )
            };
            checks.push(DoctorCheck::new(
                "declared-value-vocabulary",
                status,
                message,
            ));
        }
    }
}

/// The 1-based line of `key` (a dotted path such as `statuses.pending`) inside
/// record type `type_name`'s block of the configuration text, read by
/// indentation; `None` when the text does not show it, as for a config split
/// across files.
fn config_line(text: &str, type_name: &str, key: &str) -> Option<usize> {
    let lines: Vec<&str> = text.lines().collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let start = lines
        .iter()
        .position(|l| l.trim_start().trim_end() == format!("{type_name}:") && indent(l) > 0)?;
    let base = indent(lines[start]);
    let mut from = start;
    let mut depth = base;
    for part in key.split('.') {
        let found = lines
            .iter()
            .enumerate()
            .skip(from + 1)
            .take_while(|(_, l)| l.trim().is_empty() || indent(l) > depth)
            .find(|(_, l)| l.trim_start().starts_with(&format!("{part}:")))?;
        from = found.0;
        depth = indent(found.1);
    }
    Some(from + 1)
}

/// A declared entry the configuration then holds no rule to: the rule that
/// reports it is on by declaration, so only a `rules:` entry turning it off
/// leaves the declaration reporting nothing. A checklist whose
/// rule is off is refused at load instead.
fn declared_entry_checks(
    config: &urzua_core::config::Config,
    name: &str,
    cfg: &urzua_core::config::RecordTypeConfig,
    checks: &mut Vec<DoctorCheck>,
) {
    use urzua_core::rules::{
        effective_level, RULE_RELATION_SUPERSESSION_STATUS, RULE_STATUS_FORBIDDEN_FIELD_PRESENT,
        RULE_STATUS_REQUIRED_FIELD_MISSING,
    };
    let Some(decl) = cfg.status_decl() else {
        return;
    };
    let entries = [
        (
            "statuses.require",
            !decl.require.is_empty(),
            RULE_STATUS_REQUIRED_FIELD_MISSING,
        ),
        (
            "statuses.forbid",
            !decl.forbid.is_empty(),
            RULE_STATUS_FORBIDDEN_FIELD_PRESENT,
        ),
        (
            "statuses.superseded",
            decl.superseded.is_some(),
            RULE_RELATION_SUPERSESSION_STATUS,
        ),
    ];
    for (key, declared, rule) in entries {
        if declared && effective_level(config, rule) == urzua_core::config::RuleLevel::Off {
            checks.push(DoctorCheck::new(
                "declared-entry-rule-off",
                DoctorStatus::Warn,
                format!(
                    "record type '{name}' declares `{key}`, but `{rule}` is turned off under `rules:`, so the declaration reports nothing: remove the `rules:` entry or give it a level"
                ),
            ));
        }
    }
}

/// Required sections of a type while `section.required` is off, as it is until
/// a configuration names it (`BUG-316`).
fn unchecked_sections(
    config: &urzua_core::config::Config,
    name: &str,
    cfg: &urzua_core::config::RecordTypeConfig,
) -> Option<DoctorCheck> {
    use urzua_core::rules::{effective_level, RULE_SECTION_REQUIRED as RULE};
    let sections = urzua_core::document_model::declared_model(name, cfg)
        .ok()??
        .sections?;
    let off = effective_level(config, RULE) == urzua_core::config::RuleLevel::Off;
    (off && !sections.required.is_empty()).then(|| {
        DoctorCheck::new(
            "declared-entry-rule-off",
            DoctorStatus::Warn,
            format!(
                "record type '{name}' declares `sections.required`, but `{RULE}` is off, so a record that lacks one of the sections is not reported: give `{RULE}` a level under `rules:`"
            ),
        )
    })
}

/// A type whose records can name what replaced them, and that does not say
/// which status means replaced (`ADR-117`): advice, since the key is opt-in.
fn superseded_status_suggestion(
    config: &urzua_core::config::Config,
    name: &str,
    cfg: &urzua_core::config::RecordTypeConfig,
) -> Option<DoctorCheck> {
    use urzua_core::supersession::{link_fields, LinkFields};
    let fields = match link_fields(config, name) {
        LinkFields::Undeclared => return None,
        LinkFields::TwoWay(field) => format!("'{field}'"),
        LinkFields::Paired(pair) => format!("'{}' and '{}'", pair.forward, pair.inverse),
    };
    let decl = cfg.status_decl();
    if decl.as_ref().is_some_and(|d| d.superseded.is_some()) {
        return None;
    }
    let values = match decl.filter(|d| !d.values.is_empty()) {
        Some(d) => format!("one of its `statuses.values` ({})", d.values.join(", ")),
        None => {
            "a status it declares under `statuses.values`, which it does not have yet".to_string()
        }
    };
    let rule = urzua_core::rules::RULE_RELATION_SUPERSESSION_RECIPROCITY;
    let beside = if urzua_core::rules::effective_level(config, rule)
        == urzua_core::config::RuleLevel::Off
    {
        format!("; enable `{rule}` under `rules:` with it, since the key turns on only `relation.supersession-status`, and a link written on one side only is reported by `{rule}`")
    } else {
        String::new()
    };
    Some(DoctorCheck::new(
        "superseded-status-undeclared",
        DoctorStatus::Info,
        format!(
            "record type '{name}' links a replaced record and its replacement through {fields}, and declares no `statuses.superseded`, so `urzua check` does not report a replaced record that still reads as accepted, or a replaced one that names no replacement: set it to the status that means replaced, {values}{beside}"
        ),
    ))
}

/// One check per record type that declares required sections (`MILE-6`): the
/// type's template, `.urzua/templates/<type>.md`, has a heading for each of
/// them. A template that lacks one scaffolds records that `section.required`
/// reports the moment they are written, so the disagreement is a `warn` here,
/// naming each missing section. A type with no template has nothing to compare
/// (`urzua new` scaffolds it from the declaration), and a template that cannot
/// be read is an `error`: not knowing is not agreeing. A type that declares no
/// required section is not listed.
fn template_section_checks(
    config: &urzua_core::config::Config,
    repo_root: &std::path::Path,
    checks: &mut Vec<DoctorCheck>,
) {
    const CHECK: &str = "template-sections";
    for name in config.sorted_type_names() {
        let type_config = &config.record_types[name];
        let Ok(Some(model)) = urzua_core::document_model::declared_model(name, type_config) else {
            continue;
        };
        let Some(decl) = model.sections.filter(|d| !d.required.is_empty()) else {
            continue;
        };
        let rel = format!(".urzua/templates/{name}.md");
        let (status, message) = match urzua_io::read_to_string(&repo_root.join(&rel)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
                DoctorStatus::Ok,
                format!("record type '{name}' has no template at {rel}; there is nothing to compare its required sections with"),
            ),
            Err(e) => (
                DoctorStatus::Error,
                format!("could not read {rel}: {e} -- cannot tell whether the template and the configuration agree"),
            ),
            Ok(text) => {
                let missing =
                    urzua_core::rules::template_missing_sections(name, type_config, &text);
                if missing.is_empty() {
                    (
                        DoctorStatus::Ok,
                        format!(
                            "{rel} has a heading for each of the {} required section(s) of '{name}'",
                            decl.required.len()
                        ),
                    )
                } else {
                    let named: Vec<String> = missing
                        .iter()
                        .map(|r| format!("`{} {}`", "#".repeat(usize::from(r.level)), r.name))
                        .collect();
                    (
                        DoctorStatus::Warn,
                        format!(
                            "{rel} has no heading for the required section(s) {} of '{name}', so a record made from it fails section.required; add the heading(s) to the template or correct the declaration",
                            named.join(", ")
                        ),
                    )
                }
            }
        };
        checks.push(DoctorCheck::new(CHECK, status, message));
    }
}

/// Whether any workflow under `.github/workflows` invokes the checker.
///
/// Every workflow, not one by name. Reading `ci.yml` alone reported that a
/// repository was unwired when its invocation lived in a differently named
/// workflow (BUG-91).
///
/// No error swallowed. "No workflow invokes the checker" and "the workflows
/// could not be read" are different answers, and collapsing them reports
/// confidently about a directory never opened -- the defect this check was
/// just fixed for, one level down. Only an absent directory is a warning.
fn workflows_invoke_checker(workflows_dir: &std::path::Path) -> Result<bool, String> {
    match std::fs::read_dir(workflows_dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("could not read {}: {e}", workflows_dir.display())),
        Ok(entries) => {
            let mut found = false;
            let mut failure: Option<String> = None;
            for entry in entries {
                let path = match entry {
                    Ok(entry) => entry.path(),
                    Err(e) => {
                        failure = Some(format!(
                            "could not read an entry of {}: {e}",
                            workflows_dir.display()
                        ));
                        break;
                    }
                };
                if !path.extension().is_some_and(|e| e == "yml" || e == "yaml") {
                    continue;
                }
                match std::fs::read_to_string(&path) {
                    Ok(content) => {
                        // `urzua-gate` is urzua's own reusable action
                        // (MILE-180), which runs `urzua check` for the caller.
                        if invokes_urzua(&content, Some("check"), true) {
                            found = true;
                            break;
                        }
                    }
                    Err(e) => {
                        failure = Some(format!("could not read {}: {e}", path.display()));
                        break;
                    }
                }
            }
            match failure {
                Some(message) => Err(message),
                None => Ok(found),
            }
        }
    }
}

fn ci_wired_check(repo_root: &std::path::Path) -> DoctorCheck {
    let workflows_dir = repo_root.join(".github/workflows");
    match workflows_invoke_checker(&workflows_dir) {
        Err(message) => DoctorCheck::new(
            "ci-wired",
            DoctorStatus::Error,
            format!(
                "{message} -- cannot tell whether the checker is wired in, which is not the same as it not being"
            ),
        ),
        Ok(true) => DoctorCheck::new(
            "ci-wired",
            DoctorStatus::Ok,
            "a workflow invokes `urzua check` or the urzua-gate action".to_string(),
        ),
        Ok(false) => DoctorCheck::new(
            "ci-wired",
            DoctorStatus::Warn,
            format!(
                "no workflow in {} invokes `urzua check` or the urzua-gate action -- a check that exists but is never run reports nothing to anyone",
                workflows_dir.display()
            ),
        ),
    }
}
