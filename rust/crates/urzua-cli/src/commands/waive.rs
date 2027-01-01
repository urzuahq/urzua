//! `urzua waive --from-report` (ADR-91, SPEC-25): drafts one pending waiver per
//! rule and file for the current findings. It runs `check` in process, so a
//! draft is never built from a stale report. Without `--apply` it previews and
//! writes nothing; with it, it writes each draft as `urzua new` writes a record.
//!
//! The judging (which findings, how they group, what the `Reason` is) is pure
//! and lives in `urzua_core::waive`; the numbering and the scaffold are the
//! ones `urzua new` uses. Each function stays under 100 lines.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use urzua_core::config::RecordTypeConfig;
use urzua_core::report::FailingAs;
use urzua_core::report::{
    CouldNotRun, DetailValue, Failure, Notice, NoticeSeverity, ReportStatus, WaiveDraft,
    WaiveFindings, WaiveReport, WaiveStatus,
};
use urzua_core::waive::{self, Filters, Group, Narrowing, PendingChoice, SkipReason};
use urzua_core::waiver::SuppressionType;

use super::check::{self, CheckArgs};
use super::new::{
    build_filename, disabled_pull_report, lookup_record_type, number_record, scan_pull_requests,
    write_new_record, Numbered,
};
use crate::emit;
use crate::session::Session;

const RULE_FIELD: &str = "Rule";
const SCOPE_FIELD: &str = "Scope";
/// Notice subject for a waiver type that lists neither `Variant` nor `Key-path`.
const NOTICE_NARROWING: &str = "waive.narrowing";
/// Notice subject for a run that drafts nothing while warnings are open.
const NOTICE_BELOW_FAIL_ON: &str = "waive.below-fail-on";

/// The `urzua waive` command line.
#[derive(clap::Args)]
pub struct WaiveArgs {
    /// Draft from the current findings (the only source today).
    #[arg(long, required = true)]
    from_report: bool,
    /// Only findings of these rules (comma-separated or repeated).
    #[arg(long, value_delimiter = ',')]
    rule: Vec<String>,
    /// Only findings in this file or under this directory (repeatable; a path, not a glob).
    #[arg(long)]
    path: Vec<PathBuf>,
    /// Author named in each draft's revision log; defaults to the git identity.
    #[arg(long, value_parser = crate::filled)]
    by: Option<String>,
    /// Write the drafts. Without it nothing is written.
    #[arg(long, conflicts_with = "as_of")]
    pub apply: bool,
}

pub fn run(config_path: Option<PathBuf>, args: WaiveArgs) -> ExitCode {
    match execute(config_path, args) {
        Ok(report) => emit(&report),
        Err(e) => emit(&CouldNotRun::from_failure(e)),
    }
}

/// Everything a draft is built from, resolved once.
struct Ctx {
    session: Session,
    type_name: String,
    st: SuppressionType,
    pending: PendingChoice,
    template: Option<String>,
    author: String,
    owner: bool,
    /// Which of `Variant` and `Key-path` the waiver type admits, so which a draft carries.
    narrowing: Narrowing,
    /// The identity substitution `resolve_identity` reports, as a notice.
    notices: Vec<Notice>,
}

fn type_config(ctx: &Ctx) -> &RecordTypeConfig {
    &ctx.session.config.record_types[&ctx.type_name]
}

fn execute(config_path: Option<PathBuf>, args: WaiveArgs) -> Result<WaiveReport, Failure> {
    execute_with(config_path, args, &mut write_draft)
}

/// One draft's file write, as `new` writes a record.
fn write_draft(ctx: &Ctx, b: &Built) -> Result<(), String> {
    let root = &ctx.session.repo_root;
    let dir = root.join(&type_config(ctx).dir);
    let gate = ctx.session.config.authority.as_ref();
    write_new_record(gate, root, &dir, &root.join(&b.path), &b.content)
}

fn execute_with(
    config_path: Option<PathBuf>,
    args: WaiveArgs,
    write: &mut dyn FnMut(&Ctx, &Built) -> Result<(), String>,
) -> Result<WaiveReport, Failure> {
    let WaiveArgs {
        rule: rules,
        path: paths,
        by,
        apply,
        from_report: _,
    } = args;
    let ctx = open_ctx(config_path.clone(), by)?;
    let filters = filters(&ctx.session.repo_root, rules, &paths)
        .failing(urzua_core::report::FailureKind::Usage)?;
    let report = check::execute(config_path.clone(), CheckArgs::default())?;
    if report.status == ReportStatus::NotRun {
        return Err(Failure::environment("`urzua check` established nothing (no rule examined a record), so there is no report to draft from"));
    }
    let today = urzua_io::today();
    let waivers = urzua_core::waiver::load_suppressions(&ctx.session.records, &ctx.st);
    let records = waiver_records(&ctx);
    let plan = waive::plan(
        &report.findings,
        report.fail_on,
        (&waivers, &records),
        (&today, ctx.narrowing),
        &filters,
    );
    let mut skipped = plan.skipped;
    let mut notices = ctx.notices.clone();
    let mut drafts = Vec::new();
    let mut error = None;
    if !plan.groups.is_empty() {
        // Held to the end of the run, as `new` holds it: numbering and writing
        // happen under the lock.
        let (_lock, mut numbering) = number(&ctx, apply, &mut notices)?;
        let (groups, resolved) = settle(&ctx, &numbering, config_path, plan.groups)?;
        skipped.extend(resolved);
        let mut built = build(&ctx, &numbering, &groups)
            .failing(urzua_core::report::FailureKind::Environment)?;
        if apply {
            error = write_all(&ctx, &mut numbering, &groups, &mut built, write).err();
        }
        drafts = built.into_iter().map(|b| b.draft).collect();
    }
    if drafts.is_empty() {
        notices.extend(below_fail_on(&plan.below));
    }
    let status = status_of(error.as_deref(), &drafts);
    let error_kind = (status == WaiveStatus::NotRun && error.is_some())
        .then_some(urzua_core::report::FailureKind::Environment);
    Ok(WaiveReport {
        status,
        mode: if apply { "apply" } else { "dry-run" },
        pending_value: ctx.pending.value,
        pending_source: ctx.pending.source,
        drafts,
        skipped,
        unmatched_filters: plan.unmatched,
        error,
        error_kind,
        notices,
    })
}

/// Says that what the run passed over does not block, so that an empty list of
/// drafts is not read as an empty report.
fn below_fail_on(below: &BTreeMap<String, usize>) -> Option<Notice> {
    if below.is_empty() {
        return None;
    }
    let total: usize = below.values().sum();
    let by_rule: Vec<String> = below.iter().map(|(r, n)| format!("{r} ({n})")).collect();
    let mut notice = Notice::new(
        NoticeSeverity::Info,
        NOTICE_BELOW_FAIL_ON,
        format!(
            "{total} warning(s) were not drafted for, because a warning does not block under `fail_on: error` and needs no waiver: {}. To hold a rule and waive what it finds today, set it to `error` under `rules`, or set `fail_on: warning` to hold every rule at `warn`, then run this again",
            by_rule.join(", ")
        ),
    );
    notice.detail = Some(BTreeMap::from([
        ("count".to_string(), DetailValue::Text(total.to_string())),
        (
            "rules".to_string(),
            DetailValue::List(below.keys().cloned().collect()),
        ),
    ]));
    Some(notice)
}

/// `partial-failure` when an `--apply` failed after writing some drafts, `not-run`
/// when it failed before writing any.
fn status_of(error: Option<&str>, drafts: &[WaiveDraft]) -> WaiveStatus {
    match error {
        None => WaiveStatus::Ok,
        Some(_) if drafts.iter().any(|d| d.written) => WaiveStatus::PartialFailure,
        Some(_) => WaiveStatus::NotRun,
    }
}

/// The paths of the suppression type's records: a finding inside one is a draft's
/// own, and is never drafted for.
fn waiver_records(ctx: &Ctx) -> std::collections::HashSet<PathBuf> {
    ctx.session
        .records
        .iter()
        .filter(|r| r.record_type == ctx.type_name)
        .map(|r| r.path.clone())
        .collect()
}

/// The numbering lock (with `new.check_open_prs`, taken only for `--apply`) and
/// the next free number, built once: its notices print once.
fn number(
    ctx: &Ctx,
    apply: bool,
    report_notices: &mut Vec<Notice>,
) -> Result<(Option<super::new_refs::NumberingLock>, Numbered), Failure> {
    let session = &ctx.session;
    let mut pull = disabled_pull_report();
    let mut notices = Vec::new();
    let lock = if apply {
        scan_pull_requests(
            &session.repo_root,
            &session.config.new,
            &mut pull,
            &mut notices,
        )
        .failing(urzua_core::report::FailureKind::Environment)?
    } else {
        None
    };
    let numbering = number_record(
        &session.repo_root,
        &ctx.type_name,
        type_config(ctx),
        &session.config.new,
        &mut pull,
        &mut notices,
    )
    .failing(urzua_core::report::FailureKind::Environment)?;
    report_notices.extend(notices);
    Ok((lock, numbering))
}

/// The refusal where the configuration declares no suppression type: there is
/// nowhere to draft to, and the next command adds the type.
fn no_waiver_type(session: &Session, config: Option<&std::path::Path>) -> Failure {
    let argv = crate::commands::init_greenfield::suppression_argv(config);
    Failure::with_next(
        urzua_core::report::FailureKind::Config,
        format!(
            "no record type in {} holds waivers (one declares `role: suppression`, or is named '{}'), so there is nowhere to draft one",
            session.config_path.display(),
            session.config.suppression_type()
        ),
        urzua_core::report::NextAction::runs_as_printed(
            argv,
            "adds the built-in waiver type, its template and its directory; then run this command again",
        ),
    )
}

/// Opens the repository and proves the draft can be written and would be
/// ineffective, before `check` runs: every refusal is exit 2 with nothing written.
fn open_ctx(config_path: Option<PathBuf>, by: Option<String>) -> Result<Ctx, Failure> {
    let session = Session::open(config_path.clone())?;
    let type_name = session.config.suppression_type().to_string();
    if !session.config.record_types.contains_key(&type_name) {
        return Err(no_waiver_type(&session, config_path.as_deref()));
    }
    let type_config = lookup_record_type(&session.config, &type_name, &session.config_path)
        .failing(urzua_core::report::FailureKind::Config)?;
    let template_path = session
        .repo_root
        .join(".urzua/templates")
        .join(format!("{type_name}.md"));
    let template = urzua_io::read_to_string(&template_path).ok();
    let mut st = SuppressionType::from_config(&session.config);
    require_fields_admitted(&type_name, type_config, st.reason_field())
        .failing(urzua_core::report::FailureKind::Config)?;
    if let Some(text) = &template {
        st = st.with_template(text);
    }
    let pending = waive::choose_pending(&st).failing(urzua_core::report::FailureKind::Config)?;
    let identity = urzua_io::resolve_identity(by.as_deref(), &session.repo_root)
        .map_err(|e| format!("could not resolve an identity: {e}"))
        .failing(urzua_core::report::FailureKind::Usage)?;
    let mut notices = Vec::new();
    if let Some(warning) = identity.warning {
        notices.push(Notice {
            severity: NoticeSeverity::Warning,
            subject: crate::NOTICE_IDENTITY.to_string(),
            message: warning,
            detail: None,
        });
    }
    let owner = owner_declared(type_config, template.as_deref(), st.owner_field());
    let narrowing = narrowing_admitted(type_config);
    if narrowing
        != (Narrowing {
            variant: true,
            key_path: true,
        })
    {
        let message = format!(
            "the {type_name} type's closed field set (`known_fields`) does not list {}, so drafts do not carry {}; a waiver scoped to the configuration file needs one of them, so add {} to `known_fields`",
            missing_narrowing_fields(narrowing),
            if narrowing == Narrowing::default() { "them" } else { "it" },
            missing_narrowing_fields(narrowing),
        );
        notices.push(Notice {
            severity: NoticeSeverity::Warning,
            subject: NOTICE_NARROWING.to_string(),
            message,
            detail: None,
        });
    }
    Ok(Ctx {
        session,
        type_name,
        st,
        pending,
        template,
        author: identity.name,
        owner,
        narrowing,
        notices,
    })
}

/// A field the type lists in `required_fields` or `known_fields`, or any field
/// when the type declares no closed set.
fn admits(type_config: &RecordTypeConfig, field: &str) -> bool {
    type_config.known_fields.is_none()
        || type_config
            .declared_fields()
            .contains(&urzua_core::values::FieldName::new(field))
}

/// A draft carries `Variant` and `Key-path` only where the type admits them: a
/// closed field set that omits one would have `header.field-set-consistency`
/// report every draft, and an existing waiver type keeps drafting as before.
fn narrowing_admitted(type_config: &RecordTypeConfig) -> Narrowing {
    Narrowing {
        variant: admits(type_config, urzua_core::waiver::VARIANT_FIELD),
        key_path: admits(type_config, urzua_core::waiver::KEY_PATH_FIELD),
    }
}

fn missing_narrowing_fields(narrowing: Narrowing) -> String {
    let mut names = Vec::new();
    if !narrowing.variant {
        names.push(urzua_core::waiver::VARIANT_FIELD);
    }
    if !narrowing.key_path {
        names.push(urzua_core::waiver::KEY_PATH_FIELD);
    }
    names.join(" and ")
}

/// A closed field set that omits a field the draft writes would be reported by
/// `header.field-set-consistency` on every draft; refuse instead.
fn require_fields_admitted(
    type_name: &str,
    type_config: &RecordTypeConfig,
    reason_field: &str,
) -> Result<(), String> {
    if type_config.known_fields.is_none() {
        return Ok(());
    }
    let declared = type_config.declared_fields();
    for field in [RULE_FIELD, SCOPE_FIELD, reason_field] {
        if !declared.contains(&urzua_core::values::FieldName::new(field)) {
            return Err(format!(
                "the {type_name} type declares a closed field set (`known_fields`) that does not list {field}, which every draft carries; add it to `required_fields` or `known_fields`"
            ));
        }
    }
    Ok(())
}

/// The owner field is written only when the waiver template lists it and the
/// type declares it (`MILE-205` decision of 2026-11-13).
fn owner_declared(type_config: &RecordTypeConfig, template: Option<&str>, owner: &str) -> bool {
    let listed = template
        .map(urzua_core::new_record::template_header_fields)
        .unwrap_or_default()
        .iter()
        .any(|f| f == owner);
    listed
        && (type_config.known_fields.is_none()
            || type_config
                .declared_fields()
                .contains(&urzua_core::values::FieldName::new(owner)))
}

/// `--rule` ids this build ships, and `--path` values as repository-relative paths.
fn filters(repo_root: &Path, rules: Vec<String>, paths: &[PathBuf]) -> Result<Filters, String> {
    let mut out = Filters::default();
    for id in rules {
        let id = id.trim().to_string();
        if id.is_empty() {
            return Err("urzua waive --rule: an empty rule id (a stray comma?)".to_string());
        }
        if !urzua_core::rules::ALL_RULES.contains(&id.as_str()) {
            let hint = urzua_core::harness::nearest_name(
                &id,
                urzua_core::rules::ALL_RULES.iter().copied(),
            )
            .map(|n| format!("; did you mean '{n}'?"))
            .unwrap_or_default();
            return Err(format!(
                "urzua waive --rule: '{id}' is not a rule this build ships{hint} (`urzua rules` lists them)"
            ));
        }
        if !out.rules.contains(&id) {
            out.rules.push(id);
        }
    }
    for p in paths {
        let rel: PathBuf = crate::repo_path::shown(repo_root, p)
            .components()
            .filter(|c| !matches!(c, Component::CurDir))
            .collect();
        if !out.paths.contains(&rel) {
            out.paths.push(rel);
        }
    }
    Ok(out)
}

/// One draft: its report entry and the record text it would be written as.
struct Built {
    draft: WaiveDraft,
    path: PathBuf,
    content: String,
    /// Minted with the text; reported only once the record is written.
    stable_id: String,
}

/// Drops the findings the drafts themselves resolve, judged on the tree with
/// the drafts in memory (`ADR-91`, amendment of 2026-11-08), and judges the kept
/// set again once, so a finding resolved only by a draft that is then dropped is
/// drafted after all. When nothing remains drafted, what disappeared did so only
/// through its own draft: it persists, and is reported as that and not resolved.
fn settle(
    ctx: &Ctx,
    numbering: &Numbered,
    config_path: Option<PathBuf>,
    groups: Vec<Group>,
) -> Result<(Vec<Group>, Vec<waive::Skipped>), Failure> {
    let after = judged_with(ctx, numbering, config_path.clone(), &groups)?;
    let first = waive::drop_resolved(groups, &after);
    if first.resolved.is_empty() {
        return Ok((first.kept, Vec::new()));
    }
    if first.kept.is_empty() {
        let own = waive::skipped_groups(&first.resolved, SkipReason::ResolvedByOwnDraft);
        return Ok((Vec::new(), own));
    }
    let again = judged_with(ctx, numbering, config_path, &first.kept)?;
    let second = waive::drop_resolved(first.resolved, &again);
    let skipped = waive::skipped_groups(&second.resolved, SkipReason::ResolvedByDrafts);
    Ok((waive::merge_groups(first.kept, second.kept), skipped))
}

/// The findings of a `check` over the corpus with `groups`' drafts held in memory.
fn judged_with(
    ctx: &Ctx,
    numbering: &Numbered,
    config_path: Option<PathBuf>,
    groups: &[Group],
) -> Result<Vec<urzua_core::report::Finding>, Failure> {
    let added = build(ctx, numbering, groups)
        .failing(urzua_core::report::FailureKind::Environment)?
        .into_iter()
        .map(|b| (b.path, b.content))
        .collect();
    let report = check::execute(
        config_path,
        CheckArgs {
            added_records: added,
            ..Default::default()
        },
    )?;
    Ok(report.findings)
}

/// The drafts for `groups`, numbered consecutively from `numbering`'s number.
fn build(ctx: &Ctx, numbering: &Numbered, groups: &[Group]) -> Result<Vec<Built>, String> {
    let type_config = type_config(ctx);
    let today = urzua_io::today();
    let type_prefix = type_config
        .prefix
        .clone()
        .unwrap_or_else(|| ctx.type_name.to_ascii_uppercase());
    let mut out = Vec::new();
    for (offset, group) in groups.iter().enumerate() {
        let number = numbering.display_number + offset as u32;
        let siblings = groups
            .iter()
            .filter(|g| g.rule == group.rule && g.scope == group.scope)
            .count();
        let title: String = group
            .title(siblings)
            .chars()
            .take(ctx.session.config.waive.title_max_chars)
            .collect();
        let (_, filename) = build_filename(
            &ctx.type_name,
            type_config,
            &title,
            number,
            numbering.declared.as_ref().zip(numbering.compiled.as_ref()),
        )?;
        let base = urzua_core::new_record::ScaffoldSpec::plain(
            type_config,
            numbering.compiled.as_ref(),
            &type_prefix,
            &filename,
            number,
            &title,
            "",
            &ctx.author,
            &today,
        );
        let (content, stable_id) = scaffold(ctx, group, &base);
        let path = PathBuf::from(&type_config.dir).join(&filename);
        out.push(Built {
            draft: draft_entry(&path, group),
            path,
            content,
            stable_id,
        });
    }
    Ok(out)
}

/// Writes every draft, in order, as `new` writes a record (confined to the
/// repository, never overwriting). A number another file took since numbering is
/// taken again and the remaining drafts renumbered; any other error stops the run,
/// and the drafts not yet written stay `written: false`.
fn write_all(
    ctx: &Ctx,
    numbering: &mut Numbered,
    groups: &[Group],
    built: &mut Vec<Built>,
    write: &mut dyn FnMut(&Ctx, &Built) -> Result<(), String>,
) -> Result<(), String> {
    write_drafts(
        built,
        ctx.session.config.waive.retakes,
        &mut |b| write(ctx, b),
        &mut |from| {
            *numbering = number(ctx, false, &mut Vec::new())
                .map_err(|f| f.message)?
                .1;
            build(ctx, numbering, &groups[from..])
        },
    )
}

/// The write loop of [`write_all`], with the file write and the renumbering
/// passed in. `rebuild(i)` returns the drafts from the `i`th group on, numbered
/// afresh.
fn write_drafts(
    built: &mut Vec<Built>,
    max_retakes: usize,
    write: &mut dyn FnMut(&Built) -> Result<(), String>,
    rebuild: &mut dyn FnMut(usize) -> Result<Vec<Built>, String>,
) -> Result<(), String> {
    let mut retakes = 0;
    let mut i = 0;
    while i < built.len() {
        match write(&built[i]) {
            Ok(()) => {
                built[i].draft.written = true;
                built[i].draft.stable_id = Some(built[i].stable_id.clone());
                i += 1;
            }
            Err(e) if e.contains("already exists") && retakes < max_retakes => {
                retakes += 1;
                let rest = rebuild(i)?;
                built.truncate(i);
                built.extend(rest);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// The record text: the type's scaffold with the finding's rule and scope, the
/// pending `Reason`, the findings as the body and a revision-log row. `Expires` and
/// every other optional template key the draft does not fill are left out.
fn scaffold(
    ctx: &Ctx,
    group: &Group,
    base: &urzua_core::new_record::ScaffoldSpec,
) -> (String, String) {
    let stable_id = urzua_id::StableId::generate();
    let key_path = group.key_path.as_ref().map(|k| k.join(", "));
    let mut fields: Vec<(&str, &str)> =
        vec![(RULE_FIELD, &group.rule), (SCOPE_FIELD, &group.scope)];
    if let Some(variant) = &group.variant {
        fields.push((urzua_core::waiver::VARIANT_FIELD, variant));
    }
    if let Some(key_path) = &key_path {
        fields.push((urzua_core::waiver::KEY_PATH_FIELD, key_path));
    }
    if ctx.owner {
        fields.push((ctx.st.owner_field(), &ctx.author));
    }
    let body = findings_body(group, &ctx.session.config.waive.findings_heading);
    let note = format!(
        "Drafted by `urzua waive --from-report` (run by {}) from {} finding(s) of `{}` in `{}`; the {} is pending. **Why:** an unwaived finding at the time of drafting; a person writes the {} and the date.",
        ctx.author,
        group.findings.len(),
        group.rule,
        group.scope,
        ctx.st.reason_field(),
        ctx.st.reason_field(),
    );
    let omit = omitted_fields(ctx);
    let omit: Vec<&str> = omit.iter().map(String::as_str).collect();
    let content = urzua_core::new_record::scaffold_record(
        &urzua_core::new_record::ScaffoldSpec {
            stable_id: stable_id.as_str(),
            omit_fields: &omit,
            reason: Some((ctx.st.reason_field(), &ctx.pending.value)),
            header_fields: &fields,
            extra_body: Some(&body),
            log_row: Some(&note),
            ..*base
        },
        ctx.template.as_deref(),
    );
    (content, stable_id.as_str().to_string())
}

/// The header keys a draft leaves out: `Expires`, and every other key the
/// template lists that the type does not require and the draft does not fill
/// (`Category`, `Justified-by`). Written as `null` they would stand for a value
/// nobody gave, and a `null` pointer value fails `header.pointer-field-clean`; the
/// person who makes the waiver permanent adds the keys they need.
fn omitted_fields(ctx: &Ctx) -> Vec<String> {
    let mut omit = vec![waive::EXPIRES_FIELD.to_string()];
    let required: Vec<&str> = ctx
        .session
        .config
        .record_types
        .get(&ctx.type_name)
        .map(|t| t.required_fields.iter().map(String::as_str).collect())
        .unwrap_or_default();
    let filled = [
        RULE_FIELD,
        SCOPE_FIELD,
        ctx.st.reason_field(),
        ctx.st.owner_field(),
    ];
    for field in ctx
        .template
        .as_deref()
        .map(urzua_core::new_record::template_header_fields)
        .unwrap_or_default()
    {
        if !required.contains(&field.as_str())
            && !filled.contains(&field.as_str())
            && !omit.contains(&field)
        {
            omit.push(field);
        }
    }
    omit
}

/// The finding messages, verbatim, one per line, in a fenced block. A fenced
/// block is not read as prose, so a message naming a dangling id, a missing path
/// or a bad link is quoted without becoming a finding of the waiver itself. The
/// fence is longer than any backtick run in the quoted text.
fn findings_body(group: &Group, heading: &str) -> String {
    let lines = group.lines();
    let longest = lines
        .iter()
        .flat_map(|l| l.split(|c| c != '`').map(str::len))
        .max()
        .unwrap_or(0);
    let fence = "`".repeat((longest + 1).max(3));
    format!(
        "## {heading}\n\n{fence}text\n{}\n{fence}\n",
        lines.join("\n")
    )
}

fn draft_entry(path: &Path, group: &Group) -> WaiveDraft {
    WaiveDraft {
        path: path.to_path_buf(),
        stable_id: None,
        rule: group.rule.clone(),
        scope: group.scope.clone(),
        variant: group.variant.clone(),
        key_path: group.key_path.clone(),
        findings: WaiveFindings {
            count: group.findings.len(),
            lines: group.lines(),
        },
        written: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiver_type(required: &[&str], known: Option<&[&str]>) -> RecordTypeConfig {
        RecordTypeConfig {
            required_fields: required.iter().map(|s| s.to_string()).collect(),
            known_fields: known.map(|k| k.iter().map(|s| s.to_string()).collect()),
            ..Default::default()
        }
    }

    #[test]
    fn a_closed_field_set_that_omits_a_field_the_draft_writes_is_refused_by_name() {
        for missing in [RULE_FIELD, SCOPE_FIELD, waive::REASON_FIELD] {
            let required: Vec<&str> = [RULE_FIELD, SCOPE_FIELD, waive::REASON_FIELD]
                .into_iter()
                .filter(|f| *f != missing)
                .collect();
            let t = waiver_type(&required, Some(&["Expires"]));
            let err = require_fields_admitted("waiver", &t, "Reason").unwrap_err();
            assert!(err.contains(&format!("does not list {missing}")), "{err}");
        }
    }

    #[test]
    fn a_closed_field_set_that_lists_them_and_an_open_one_are_accepted() {
        let all = [RULE_FIELD, SCOPE_FIELD, waive::REASON_FIELD];
        assert!(require_fields_admitted(
            "waiver",
            &waiver_type(&all, Some(&["Expires"])),
            "Reason"
        )
        .is_ok());
        // Listed under `known_fields` rather than `required_fields` is declared too.
        assert!(require_fields_admitted("waiver", &waiver_type(&[], Some(&all)), "Reason").is_ok());
        // No `known_fields` is an open set: nothing to refuse.
        assert!(require_fields_admitted("waiver", &waiver_type(&[], None), "Reason").is_ok());
    }

    #[test]
    fn owner_is_declared_only_when_the_template_lists_it_and_the_type_declares_it() {
        let template = "---\nRule: null\nOwner: null\n---\n# N\n";
        let no_owner = "---\nRule: null\n---\n# N\n";
        let closed_without = waiver_type(&["Rule"], Some(&["Expires"]));
        let closed_with = waiver_type(&["Rule"], Some(&["Owner"]));
        let open = waiver_type(&["Rule"], None);
        assert!(owner_declared(&closed_with, Some(template), "Owner"));
        assert!(owner_declared(&open, Some(template), "Owner"));
        // The type does not declare it, or the template does not list it, or no template.
        assert!(!owner_declared(&closed_without, Some(template), "Owner"));
        assert!(!owner_declared(&closed_with, Some(no_owner), "Owner"));
        assert!(!owner_declared(&closed_with, None, "Owner"));
    }

    fn built(name: &str) -> Built {
        let group = Group {
            rule: "r".into(),
            scope: name.into(),
            variant: None,
            key_path: None,
            findings: Vec::new(),
        };
        Built {
            draft: draft_entry(Path::new(name), &group),
            path: PathBuf::from(name),
            content: String::new(),
            stable_id: format!("id-{name}"),
        }
    }

    #[test]
    fn a_failure_after_one_write_is_a_partial_failure_with_per_draft_written() {
        let mut drafts = vec![built("a"), built("b"), built("c")];
        let mut calls = 0;
        let err = write_drafts(
            &mut drafts,
            5,
            &mut |_| {
                calls += 1;
                if calls == 2 {
                    Err("disk full".to_string())
                } else {
                    Ok(())
                }
            },
            &mut |_| panic!("no retake for a failure that is not a taken number"),
        )
        .unwrap_err();
        assert_eq!(err, "disk full");
        let written: Vec<bool> = drafts.iter().map(|b| b.draft.written).collect();
        assert_eq!(written, [true, false, false]);
        assert_eq!(drafts[0].draft.stable_id.as_deref(), Some("id-a"));
        assert!(drafts[1].draft.stable_id.is_none());
        let entries: Vec<WaiveDraft> = drafts.into_iter().map(|b| b.draft).collect();
        assert_eq!(status_of(Some(&err), &entries), WaiveStatus::PartialFailure);
    }

    #[test]
    fn a_failure_before_any_write_is_not_run_and_no_failure_is_ok() {
        let mut drafts = vec![built("a")];
        let err = write_drafts(
            &mut drafts,
            5,
            &mut |_| Err("outside the repository".to_string()),
            &mut |_| Ok(Vec::new()),
        )
        .unwrap_err();
        let entries: Vec<WaiveDraft> = drafts.into_iter().map(|b| b.draft).collect();
        assert_eq!(status_of(Some(&err), &entries), WaiveStatus::NotRun);
        assert_eq!(status_of(None, &entries), WaiveStatus::Ok);
    }

    #[test]
    fn a_taken_number_is_taken_again_and_the_rest_renumbered() {
        let mut drafts = vec![built("a"), built("b"), built("c")];
        let mut written: Vec<String> = Vec::new();
        let mut taken = true;
        let mut rebuilt_from = None;
        write_drafts(
            &mut drafts,
            5,
            &mut |b| {
                if b.path == Path::new("b") && taken {
                    taken = false;
                    return Err("WAIVER-2 already exists".to_string());
                }
                written.push(b.path.display().to_string());
                Ok(())
            },
            &mut |from| {
                rebuilt_from = Some(from);
                Ok(vec![built("b2"), built("c2")])
            },
        )
        .unwrap();
        assert_eq!(rebuilt_from, Some(1));
        assert_eq!(written, ["a", "b2", "c2"]);
        let flags: Vec<(String, bool)> = drafts
            .iter()
            .map(|b| (b.path.display().to_string(), b.draft.written))
            .collect();
        assert_eq!(
            flags,
            [("a".into(), true), ("b2".into(), true), ("c2".into(), true)]
        );
    }

    #[test]
    fn retaking_is_bounded() {
        let mut drafts = vec![built("a")];
        let mut rebuilds = 0;
        let err = write_drafts(
            &mut drafts,
            5,
            &mut |_| Err("already exists".to_string()),
            &mut |_| {
                rebuilds += 1;
                Ok(vec![built("a")])
            },
        )
        .unwrap_err();
        assert!(err.contains("already exists"));
        assert_eq!(rebuilds, 5);
    }

    fn racing_run(retakes: Option<usize>) -> (usize, Result<WaiveReport, Failure>) {
        use std::process::Command;
        let dir = std::env::temp_dir().join(format!(
            "urzua-waive-retakes-{}-{}",
            std::process::id(),
            retakes.map_or("default".to_string(), |n| n.to_string())
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".urzua/templates")).unwrap();
        std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
        std::fs::create_dir_all(dir.join("docs/waiver")).unwrap();
        let declared = retakes.map_or(String::new(), |n| format!("waive:\n  retakes: {n}\n"));
        std::fs::write(
            dir.join(".urzua/templates/waiver.md"),
            "# NNNN -- Title\n\n> Rule: the rule\n> Scope: a path\n> Reason: why\n\n## What this covers\n\nThe finding.\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n",
        )
        .unwrap();
        std::fs::write(
            dir.join(".urzua/config.yaml"),
            format!("schema_version: 2\nfail_on: warning\nrules: {{header.required-fields: error, field.quality: error, field.pending: warn}}\nrecord_types:\n  adr:\n    dir: docs/adr\n    prefix: ADR\n    header_shape: yaml-frontmatter\n    required_fields: [Status, Date, Author, Owner]\n    known_fields: [Note]\n  waiver:\n    dir: docs/waiver\n    prefix: WAIVER\n    role: suppression\n    header_shape: yaml-frontmatter\n    required_fields: [Rule, Scope, Reason]\n    known_fields: [Expires, Variant, Key-path]\n    effective_requires: [Reason, Expires]\n    revision_log:\n      marker: \"**Revision log**\"\n      required: true\n      classes: [substantive, structural]\n      class_column: Class\n      date_column: Date\n      tool_class: structural\n{declared}"),
        )
        .unwrap();
        std::fs::write(
            dir.join("docs/adr/ADR-1-a.md"),
            "---\nStatus: Proposed\nDate: TBD\nAuthor: pending\n---\n# 1 - X\n",
        )
        .unwrap();
        for args in [
            &["init", "-q"][..],
            &["config", "user.email", "t@example.com"],
            &["config", "user.name", "t"],
            &["add", "-A"],
            &["commit", "-q", "-m", "fixture"],
        ] {
            assert!(Command::new("git")
                .args(args)
                .current_dir(&dir)
                .status()
                .unwrap()
                .success());
        }
        let mut writes = 0;
        let report = execute_with(
            Some(dir.join(".urzua/config.yaml")),
            WaiveArgs {
                from_report: true,
                rule: Vec::new(),
                path: Vec::new(),
                by: Some("tester".to_string()),
                apply: true,
            },
            &mut |_, _| {
                writes += 1;
                Err("docs/waiver/x.md already exists -- refusing to overwrite".to_string())
            },
        );
        let _ = std::fs::remove_dir_all(&dir);
        (writes, report)
    }

    /// `MILE-234`: a draft whose number another file keeps taking is written
    /// again as many times as `waive.retakes` declares, and no more.
    #[test]
    fn a_run_stops_after_the_declared_number_of_retakes() {
        for (declared, expected) in [(Some(0), 1), (Some(1), 2), (Some(3), 4), (None, 6)] {
            let (writes, report) = racing_run(declared);
            let report = report.unwrap_or_else(|f| panic!("{}", f.message));
            assert!(
                report
                    .error
                    .as_deref()
                    .is_some_and(|e| e.contains("already exists")),
                "{declared:?}: {:?}",
                report.error
            );
            assert_eq!(writes, expected, "retakes {declared:?}");
        }
    }

    /// A type with a closed field set drafts with the fields it lists and no others.
    #[test]
    fn a_draft_carries_only_the_narrowing_fields_the_type_admits() {
        let open = RecordTypeConfig::default();
        assert_eq!(
            narrowing_admitted(&open),
            Narrowing {
                variant: true,
                key_path: true
            }
        );
        let closed = waiver_type(&["Rule"], Some(&["Expires"]));
        assert_eq!(narrowing_admitted(&closed), Narrowing::default());
        let one = waiver_type(&["Rule"], Some(&["Variant"]));
        assert_eq!(
            narrowing_admitted(&one),
            Narrowing {
                variant: true,
                key_path: false
            }
        );
    }
}
