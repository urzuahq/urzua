//! `urzua check` (SPEC-2): the validator.
//!
//! `run` composes four stages, each a function of at most 100 lines:
//!
//! 1. `open_session` and `narrow`: find the repository, load the corpus whole,
//!    and decide what the run reports on (path scopes, `--base`).
//! 2. `load_context`: read everything a rule is handed rather than opens
//!    (claim, published, index and source files, drift, the refs snapshot).
//! 3. `run_rules`: the three rule phases, with `scope_findings` between the
//!    second and the third.
//! 4. `build_report`: waivers, then the status from the pure `derive_status`.
//!
//! Every filesystem read lives in `discovery`; `urzua-core` stays pure.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::compact_report::CompactCheckReport;
use urzua_core::config::{Config, ReportForm, RuleLevel, RuleSetting};
use urzua_core::refs_snapshot::RefsSnapshot;
use urzua_core::report::FailingAs;
use urzua_core::report::FailureKind;
use urzua_core::report::{BaselineInfo, DetailValue, Failure};
use urzua_core::report::{
    CheckReport, CouldNotRun, DiffScope, Finding, FindingSeverity, Notice, NoticeSeverity,
    RuleExecution, ScopeInfo,
};
use urzua_core::rules;

use crate::base_config::{BaseConfig, Refusal, REPAIR};
use crate::discovery::{
    path_is_inside_repo, read_claim_files, read_index_artifacts, scope_to_requested_paths,
};
use crate::emit;
use crate::gate::derive_status;
use crate::session::Session;

/// What the command line asked to narrow the run to.
struct Opened {
    session: Session,
    requested_scopes: Vec<PathBuf>,
    changed: Option<urzua_io::GitChanges>,
    /// What a `--base` run reads from the checkout, noted as it is read.
    reads: Option<urzua_io::Reads>,
    prospective: Option<Prospective>,
}

impl Opened {
    /// Puts the proposed content of `path` (read from stdin when not given) in
    /// the corpus and narrows the run to it.
    fn propose(&mut self, path: &Path, content: Option<String>) -> Result<(), Failure> {
        let proposal = propose(&mut self.session, path, content).failing(FailureKind::Usage)?;
        self.requested_scopes = vec![proposal.path.clone()];
        self.prospective = Some(proposal);
        Ok(())
    }
}

/// One record's proposed content (`--stdin-path`, `MILE-191`). It replaces the
/// record's on-disk copy (or adds a record) in the session before any rule
/// runs, so `urzua-core` only ever sees records and text, never a path to read.
struct Prospective {
    path: PathBuf,
    content: String,
}

/// What the run reports on. The corpus a pointer resolves against stays whole
/// (`BUG-60`, `MILE-123`); this only narrows what is *reported on*.
struct ReportScope {
    requested: Vec<PathBuf>,
    changed: Option<urzua_io::GitChanges>,
    diff: Option<DiffScope>,
    in_scope: HashSet<PathBuf>,
    /// How many records the diff reached before a path argument narrowed it.
    reached_before_narrowing: usize,
    prospective: Option<Prospective>,
    /// `--base HEAD`: the work tree against its own last commit.
    base_is_head: bool,
}

impl ReportScope {
    fn whole_corpus(&self) -> bool {
        self.requested.is_empty() && self.diff.is_none()
    }
}

/// Everything a rule is handed rather than opens, read once.
struct Context<'a> {
    session: &'a Session,
    claims: Vec<(String, String)>,
    trailer_claims: Vec<(String, String)>,
    published_files: Vec<rules::PublishedFile>,
    boundaries: Vec<rules::ResolvedBoundary>,
    ignore_marker: Option<String>,
    index_artifacts: Vec<rules::IndexArtifact>,
    override_log: Option<rules::OverrideLog>,
    back_pointer_sources: Option<rules::BackPointerSources>,
    decision_gate_sources: Option<rules::BackPointerSources>,
    code_citation_sources: Option<rules::BackPointerSources>,
    document_sources: Option<rules::BackPointerSources>,
    back_pointed: rules::BackPointerEvidence,
    drift: crate::discovery::DriftedRecords,
    claim_ages: HashMap<PathBuf, u64>,
    /// `embodiment.claim-expired`'s inputs (`ADR-97`): the commit time of each
    /// record's `Realized-by` line and its first-cycle offset seed.
    claim_line_times: HashMap<PathBuf, i64>,
    claim_seeds: HashMap<PathBuf, u64>,
    /// The evidence pins that no longer match their file (`embodiment.pin-stale`).
    stale_pins: rules::StalePinScan,
    now_unix: i64,
    refs_snapshot: Result<RefsSnapshot, String>,
    record_index: rules::RecordIndex<'a>,
    collisions: Vec<rules::IdentifierCollision<'a>>,
    untracked_records: rules::UntrackedRecords,
    live_paths: Vec<PathBuf>,
    changed_paths: Option<Vec<PathBuf>>,
    /// The changed paths that did not exist at the merge base; `None` without `--base`.
    added_paths: Option<Vec<PathBuf>>,
    /// The added paths that are a rename (`header.scaffold-mismatch`); empty
    /// unless that rule is enabled.
    renamed_paths: HashSet<PathBuf>,
    /// The fetched pull-request refs' holders of the ids this diff adds
    /// (`identity.open-pr-collision`); empty unless that rule is enabled.
    pull_ref_claims: rules::PullRefClaims,
    committed_statuses: Option<HashMap<PathBuf, rules::CommittedStatus>>,
    committed_headers: Option<rules::CommittedHeaders>,
    deleted_records: Vec<rules::DeletedRecord>,
    /// The identities from `--actors` (`MILE-200`).
    actors: Option<urzua_core::authority::Actors>,
    /// The changed records carrying a receipt row, read only on a run with no
    /// actors file (`ADR-102`).
    session_receipts: Option<HashSet<PathBuf>>,
    /// `--actors-expected` (`MILE-375`).
    actors_expected: bool,
    /// The base revision's `authority` table (`authority.decider_table`).
    base_authority: urzua_core::authority::BaseAuthority,
    /// The full commit id `base_authority` was read from.
    base_authority_rev: Option<String>,
    /// The commits that hold the tables a `--base` diff is judged by.
    table_commits: TableCommits,
    /// The base revision's protected-paths judge's answers (`MILE-439`).
    path_judgements: Option<rules::PathJudgements>,
    base_record_types:
        Option<std::collections::BTreeMap<String, urzua_core::config::RecordTypeConfig>>,
    /// The checkout's config with the base revision's stricter decider-gate
    /// settings applied (the rule's level and options, an `authority` the head
    /// dropped); `None` when the head's own config is what runs.
    gate_config: Option<Config>,
    /// The exit threshold in force: the stricter of the head's `fail_on` and,
    /// under `authority.decider_table: base`/`both`, the base's.
    fail_on: urzua_core::config::FailOn,
    repo_root: PathBuf,
    base_text: HashMap<PathBuf, String>,
    base_logs: Option<rules::BaseLogs>,
    base_drift: HashMap<PathBuf, HashSet<String>>,
    added_row_days: HashMap<PathBuf, rules::RowWindows>,
    templates: urzua_core::new_record::TemplateValues,
    /// `section.order`'s template texts, by type (`MILE-104`).
    template_texts: HashMap<String, String>,
    /// A proposed record is being judged (`--stdin-path`).
    record_only: bool,
    /// `--rules`: the only rules to run (`ADR-79`); `None` runs every declared rule.
    selected: Option<HashSet<String>>,
    /// Where the run's files are, as a finding names them: the working tree, or
    /// under `--at` the commit (`MILE-399`).
    tree: String,
}

/// `revision-log.version-bump-required` judges a changed record against the
/// merge base's copy, so that copy is read here (`BUG-51`) and handed over as
/// data; so does `section.decided-body-changed` (`MILE-350`), for the records
/// of the types it lists, and `embodiment.claim-renewal-unattested` (`ADR-97`), for the
/// records of the types `embodiment.claim-expired` lists. Only the changed
/// records one of them reads are read; a record new in the diff has no
/// merge-base copy and gets no entry.
fn load_base_text(
    session: &Session,
    changes: Option<&urzua_io::GitChanges>,
    pin_level: RuleLevel,
    notices: &mut Vec<Notice>,
) -> Result<HashMap<PathBuf, String>, String> {
    let mut out = HashMap::new();
    let Some(changes) = changes else {
        return Ok(out);
    };
    let config = &session.config;
    let bump = enabled_setting(config, rules::RULE_REVISION_LOG_VERSION_BUMP_REQUIRED).is_some();
    let renewal =
        enabled_setting(config, rules::RULE_EMBODIMENT_CLAIM_RENEWAL_UNATTESTED).is_some();
    let decided: Option<rules::DecidedBodyOpts> =
        config.enabled_rule_opts(rules::RULE_SECTION_DECIDED_BODY_CHANGED);
    let decided_types: Vec<&String> = decided
        .as_ref()
        .map(|o| o.decision_types.keys().collect())
        .unwrap_or_default();
    let pins = pin_level != RuleLevel::Off;
    if !bump && !renewal && !pins && decided_types.is_empty() {
        return Ok(out);
    }
    let expiry: rules::ClaimExpiredOpts = config.rule_opts(rules::RULE_EMBODIMENT_CLAIM_EXPIRED);
    let mut renames: Option<HashMap<PathBuf, PathBuf>> = None;
    for record in &session.records {
        let wanted_by_bump = bump
            && config
                .record_types
                .get(&record.record_type)
                .is_some_and(|t| t.version_bump().is_some());
        let wanted_by_renewal = renewal
            && expiry
                .periods
                .iter()
                .any(|p| p.record_type == record.record_type);
        let wanted_by_decided = decided_types.contains(&&record.record_type);
        if !(wanted_by_bump || wanted_by_renewal || wanted_by_decided || pins)
            || !changes.changed.contains(&record.path)
        {
            continue;
        }
        // A path added since the merge base (a rename's new name too) has no
        // copy there: not an error, and not examined. Any other failure to read
        // the merge base's copy is disclosed, since the record then goes
        // unexamined.
        // A path added since the merge base has no copy there, unless it is a
        // rename: the pin rule then judges it against the copy under its old
        // name, so renaming a record is not a way past it.
        let base_path = if changes.added.contains(&record.path) {
            let renamed = (pins || wanted_by_decided).then(|| {
                let renames = renames.get_or_insert_with(|| {
                    urzua_io::renamed_paths_since(&session.repo_root, &changes.merge_base)
                        .unwrap_or_default()
                });
                crate::diff_scope::renamed_from(
                    &session.repo_root,
                    config,
                    record,
                    changes,
                    renames,
                    rules::RULE_DIFF_PIN_CHANGED_UNATTESTED,
                    notices,
                )
            });
            match renamed.flatten() {
                Some(old) => old,
                None => continue,
            }
        } else {
            record.path.clone()
        };
        match urzua_io::read_at_commit(&session.repo_root, &changes.merge_base, &base_path) {
            Ok(text) => {
                out.insert(record.path.clone(), text);
            }
            Err(e) => notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: if wanted_by_bump {
                    rules::RULE_REVISION_LOG_VERSION_BUMP_REQUIRED
                } else if wanted_by_renewal {
                    rules::RULE_EMBODIMENT_CLAIM_RENEWAL_UNATTESTED
                } else if wanted_by_decided {
                    rules::RULE_SECTION_DECIDED_BODY_CHANGED
                } else {
                    rules::RULE_DIFF_PIN_CHANGED_UNATTESTED
                }
                .to_string(),
                message: format!(
                    "{}: could not read the merge base's copy, so the record is not examined: {e}",
                    record.path.display()
                ),
                detail: None,
            }),
        }
    }
    Ok(out)
}

/// The level `revision-log.row-removed` runs at and what it reads. Nothing for
/// a proposed record or `--base HEAD`: both compare with the branch's own last
/// commit, whose rows the branch may still correct.
fn read_base_logs(
    session: &Session,
    scope: &ReportScope,
    notices: &mut Vec<Notice>,
) -> (RuleLevel, Option<rules::BaseLogs>) {
    let rule = rules::RULE_REVISION_LOG_ROW_REMOVED;
    let changes = scope.changed.as_ref().filter(|_| !scope.base_is_head);
    let level = base_rule_level(session, rule, changes, notices);
    let logs = changes
        .filter(|_| level != RuleLevel::Off)
        .map(|c| load_base_logs(session, c, notices));
    (level, logs)
}

/// What `revision-log.row-removed` reads of the merge base: each changed
/// record's copy, paired across a rename, and the log identity its type had
/// there. Read from the whole change: a pending merge that keeps one side of a
/// record leaves it as `HEAD` has it, and that is how a row of the other side
/// is lost.
fn load_base_logs(
    session: &Session,
    changes: &urzua_io::GitChanges,
    notices: &mut Vec<Notice>,
) -> rules::BaseLogs {
    let rule = rules::RULE_REVISION_LOG_ROW_REMOVED;
    let (root, config) = (&session.repo_root, &session.config);
    let changes = changes.unnarrowed();
    let base_types = load_base_record_types(
        session,
        changes,
        notices,
        (
            rule,
            "a record's revision log at the merge base is found by the head's declarations",
        ),
    );
    let mut out = rules::BaseLogs::default();
    let mut renames: Option<HashMap<PathBuf, PathBuf>> = None;
    for record in &session.records {
        if !changes.changed.contains(&record.path) {
            continue;
        }
        let base_path = if changes.added.contains(&record.path) {
            let renames = renames.get_or_insert_with(|| {
                urzua_io::renamed_paths_since(root, &changes.merge_base).unwrap_or_default()
            });
            match crate::diff_scope::renamed_from(
                root, config, record, changes, renames, rule, notices,
            ) {
                Some(old) => old,
                None => continue,
            }
        } else {
            record.path.clone()
        };
        match urzua_io::read_at_commit(root, &changes.merge_base, &base_path) {
            Ok(text) => drop(out.texts.insert(record.path.clone(), text)),
            Err(e) => {
                notices.push(Notice {
                    severity: NoticeSeverity::Warning,
                    subject: rule.to_string(),
                    message: format!(
                        "{}: could not read the merge base's copy, so its revision log is not compared: {e}",
                        record.path.display()
                    ),
                    detail: None,
                });
                out.unreadable.insert(record.path.clone());
                continue;
            }
        }
        let declared = base_types.as_ref().and_then(|types| {
            types
                .values()
                .find(|t| t.governs_path(&base_path))
                .or_else(|| types.get(&record.record_type))
        });
        if let Some(declared) = declared {
            out.ids
                .insert(record.path.clone(), declared.revision_log_id());
        }
        if base_path != record.path {
            out.renamed.push((base_path, record.path.clone()));
        }
    }
    out
}

/// The one change a proposed record is: its path, against HEAD's copy. A path
/// HEAD does not have is an addition, so it has nothing to compare with.
fn head_changes_for(repo_root: &Path, path: &Path) -> urzua_io::GitChanges {
    let mut changes = urzua_io::GitChanges {
        merge_base: "HEAD".to_string(),
        changed: HashSet::from([path.to_path_buf()]),
        deleted: HashSet::new(),
        added: HashSet::new(),
        unnarrowed: None,
    };
    if urzua_io::read_at_commit(repo_root, "HEAD", path).is_err() {
        changes.added.insert(path.to_path_buf());
    }
    changes
}

/// `field.quality`'s `template_placeholders` (`BUG-22`): each declared type's
/// template header, read from `.urzua/templates/<type>.md`. A type with no
/// template is simply absent. Declaring the option when no type has one is a
/// warning notice rather than a rule that quietly does nothing (the same
/// treatment as an absent `claim_paths` entry).
pub(crate) fn load_templates(
    repo_root: &Path,
    config: &Config,
    notices: &mut Vec<Notice>,
) -> Result<urzua_core::new_record::TemplateValues, String> {
    let declared = config
        .enabled_rule_opts::<rules::FieldQualityOpts>(rules::RULE_FIELD_QUALITY)
        .is_some_and(|o| o.template_placeholders);
    let mut templates = urzua_core::new_record::TemplateValues::new();
    if !declared {
        return Ok(templates);
    }
    for record_type in config.record_types.keys() {
        let path = repo_root
            .join(".urzua/templates")
            .join(format!("{record_type}.md"));
        match urzua_io::read_to_string(&path) {
            Ok(text) => {
                templates.insert(
                    record_type.clone(),
                    urzua_core::new_record::template_header_values(&text),
                );
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "field.quality: template '{}' could not be read: {e}",
                    path.display()
                ))
            }
        }
    }
    if templates.is_empty() {
        notices.push(Notice {
            severity: NoticeSeverity::Warning,
            subject: rules::RULE_FIELD_QUALITY.to_string(),
            message: "field.quality: template_placeholders is declared but no \
                      .urzua/templates/<type>.md exists for any record type -- the option reads nothing"
                .to_string(),
                detail: None,
        });
    }
    Ok(templates)
}

/// `section.order`'s template text (`MILE-104`): `.urzua/templates/<type>.md`
/// for each type declaring `sections.order: {from: template}`, read only while
/// the rule is enabled. A missing template is simply absent from the map; the
/// rule reports a missing or section-less template as a finding on each record
/// of the type, so it gates a run under `fail_on`.
pub(crate) fn load_template_texts(
    repo_root: &Path,
    config: &Config,
) -> Result<HashMap<String, String>, String> {
    let mut texts = HashMap::new();
    let enabled = |rule: &str| enabled_setting(config, rule).is_some();
    // `header.scaffold-mismatch` re-renders each type's scaffold, which reads the
    // template's header; `section.order` reads the type's sections from it.
    let scaffold = enabled(rules::RULE_HEADER_SCAFFOLD_MISMATCH);
    if !scaffold && !enabled(rules::RULE_SECTION_ORDER) {
        return Ok(texts);
    }
    let wanted: Vec<String> = if scaffold {
        config.record_types.keys().cloned().collect()
    } else {
        rules::types_reading_a_template_order(config)
            .into_iter()
            .map(|(record_type, _)| record_type)
            .collect()
    };
    for record_type in wanted {
        let path = repo_root
            .join(".urzua/templates")
            .join(format!("{record_type}.md"));
        match urzua_io::read_to_string(&path) {
            Ok(text) => {
                texts.insert(record_type, text);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "template '{}' could not be read: {e}",
                    path.display()
                ))
            }
        }
    }
    Ok(texts)
}

impl<'a> Context<'a> {
    fn rule_ctx(
        &'a self,
        may_exist: &'a dyn Fn(&Path) -> bool,
        dir_exists: &'a dyn Fn(&str) -> bool,
        read_text: &'a dyn Fn(&str) -> urzua_core::locator::SharedText,
        run: rules::RunState<'a>,
    ) -> rules::RuleCtx<'a> {
        let s = self.session;
        rules::RuleCtx {
            config: self.gate_config.as_ref().unwrap_or(&s.config),
            config_path: &s.config_path,
            records: &s.records,
            full_text: &s.full_text,
            templates: &self.templates,
            template_texts: &self.template_texts,
            index: &self.record_index,
            collisions: &self.collisions,
            untracked_records: &self.untracked_records,
            claims: &self.claims,
            trailer_claims: &self.trailer_claims,
            published_files: &self.published_files,
            boundaries: &self.boundaries,
            ignore_marker: self.ignore_marker.as_deref(),
            index_artifacts: &self.index_artifacts,
            override_log: self.override_log.as_ref(),
            back_pointer_sources: self.back_pointer_sources.as_ref(),
            decision_gate_sources: self.decision_gate_sources.as_ref(),
            code_citation_sources: self.code_citation_sources.as_ref(),
            document_sources: self.document_sources.as_ref(),
            back_pointed: &self.back_pointed,
            drifted: &self.drift.drifted,
            fresh: &self.drift.fresh,
            claim_ages: &self.claim_ages,
            claim_line_times: &self.claim_line_times,
            claim_seeds: &self.claim_seeds,
            now_unix: self.now_unix,
            base_text: &self.base_text,
            base_logs: self.base_logs.as_ref(),
            base_drift: &self.base_drift,
            added_row_days: &self.added_row_days,
            changed_paths: self.changed_paths.as_deref(),
            added_paths: self.added_paths.as_deref(),
            renamed_paths: &self.renamed_paths,
            pull_ref_claims: &self.pull_ref_claims,
            committed_statuses: self.committed_statuses.as_ref(),
            committed_headers: self.committed_headers.as_ref(),
            deleted_records: &self.deleted_records,
            actors: self.actors.as_ref(),
            session_receipts: self.session_receipts.as_ref(),
            actors_expected: self.actors_expected,
            base_authority: &self.base_authority,
            base_authority_rev: self.base_authority_rev.as_deref(),
            base_table_commit: self.table_commits.base.as_deref(),
            head_table_commit: self.table_commits.head.as_deref(),
            path_judgements: self.path_judgements.as_ref(),
            base_record_types: self.base_record_types.as_ref(),
            refs_snapshot: &self.refs_snapshot,
            tracked_paths: &s.discovered.paths,
            tree: &self.tree,
            escaping_records: &s.escaping_records,
            stale_pins: &self.stale_pins,
            live_paths: &self.live_paths,
            may_exist,
            dir_exists,
            read_text,
            run,
        }
    }
}

/// The actors file's identities; a run with one never reads the receipt rows
/// (`ADR-102`).
fn attach_actors(
    context: &mut Context<'_>,
    actors: Option<urzua_core::authority::Actors>,
    actors_expected: bool,
) {
    if actors.is_some() {
        context.session_receipts = None;
    }
    context.actors = actors;
    context.actors_expected = actors_expected;
}

/// `rule`'s setting, only when the rule is enabled.
fn enabled_setting<'c>(config: &'c Config, rule: &str) -> Option<&'c RuleSetting> {
    config.rules.get(rule).filter(|s| s.level != RuleLevel::Off)
}

/// The `urzua check` command line, gathered so `run` stays one argument wide.
#[derive(Default)]
pub struct CheckArgs {
    pub paths: Vec<PathBuf>,
    pub base: Option<String>,
    pub fail_on: Option<urzua_core::config::FailOn>,
    /// `--form`: overrides the configuration's `check.form`.
    pub form: Option<ReportForm>,
    pub stdin_path: Option<PathBuf>,
    /// The proposed content for `stdin_path`, when the caller has it already
    /// (`urzua harness run edit` judges in process); otherwise it is read from
    /// stdin.
    pub proposed: Option<String>,
    /// `--rules`: empty means every declared rule.
    pub rules: Vec<String>,
    /// `--actors`: the file the gate action writes (`MILE-200`).
    pub actors: Option<PathBuf>,
    /// `--actors-expected`: this run should have an actors file (`MILE-375`).
    pub actors_expected: bool,
    /// `--at`: the revision a `--stdin-path` proposal is judged against
    /// (`MILE-399`); `None` judges it against the work tree.
    pub at: Option<String>,
    /// Records that exist only in memory, as `(path, content)`, added to the
    /// whole-corpus run as if written (`waive --from-report` judges the tree
    /// with its drafts). Unlike `stdin_path`, the run still reports on every record.
    pub added_records: Vec<(PathBuf, String)>,
}

pub fn run(config_path: Option<PathBuf>, args: CheckArgs) -> ExitCode {
    match execute(config_path, args) {
        Ok(report) if report.form == ReportForm::Compact => {
            crate::emit_one_line(&CompactCheckReport::of(&report))
        }
        Ok(report) => emit(&report),
        Err(e) => emit(&CouldNotRun::from_failure(e)),
    }
}

/// `--rules` against what the configuration declares (`ADR-79`): an id this
/// build does not ship and an id the configuration does not declare are both
/// mistakes in the command, not findings about the corpus. Selection narrows
/// what runs and never enables a rule, so a declared-`off` rule is accepted
/// and reports `not-enabled`. Returns the ids in the order given, without
/// repeats; `None` when no selection was asked for.
fn validate_selection(
    config: &Config,
    requested: &[String],
) -> Result<Option<Vec<String>>, Failure> {
    if requested.is_empty() {
        return Ok(None);
    }
    let mut out: Vec<String> = Vec::new();
    for id in requested {
        let id = id.trim();
        if id.is_empty() {
            return Err(Failure::usage(
                "urzua check --rules: an empty rule id (a stray comma?)",
            ));
        }
        if !rules::ALL_RULES.contains(&id) {
            return Err(unknown_rule_failure(requested, id));
        }
        if !config.rules.contains_key(id) && urzua_core::rules::default_on(id).is_none() {
            return Err(Failure::usage(format!(
                "urzua check --rules: '{id}' is not declared in the configuration; --rules narrows the declared rules and never enables one"
            )));
        }
        if !out.iter().any(|o| o == id) {
            out.push(id.to_string());
        }
    }
    Ok(Some(out))
}

/// An id `--rules` names that this build does not ship, with the nearest
/// shipped id as the corrected selection when one is close.
fn unknown_rule_failure(requested: &[String], id: &str) -> Failure {
    let Some(nearest) = urzua_core::harness::nearest_name(id, rules::ALL_RULES.iter().copied())
    else {
        return Failure::of(
            FailureKind::Usage,
            format!(
                "urzua check --rules: '{id}' is not a rule this build ships (`urzua rules` lists them)"
            ),
        );
    };
    let corrected: Vec<&str> = requested
        .iter()
        .map(|r| if r.trim() == id { nearest } else { r.trim() })
        .collect();
    Failure::with_next(
        FailureKind::Usage,
        format!(
            "urzua check --rules: '{id}' is not a rule this build ships; did you mean '{nearest}'? (`urzua rules` lists them)"
        ),
        urzua_core::report::NextAction::runs_as_printed(
            ["urzua", "check", "--rules", &corrected.join(",")],
            format!("re-runs the selection with '{nearest}' for '{id}' (add back any path or flag the run had)"),
        ),
    )
}

/// Judges one record's proposed content in process, as `check --stdin-path`
/// does, for the harness cores. The path is relative to the repository root.
pub(crate) fn judge_proposed(
    config_path: Option<PathBuf>,
    path: PathBuf,
    content: String,
) -> Result<CheckReport, Failure> {
    execute(
        config_path,
        CheckArgs {
            stdin_path: Some(path),
            proposed: Some(content),
            ..Default::default()
        },
    )
}

/// The corpus one proposal was judged in, kept to judge another text of the
/// same record: loading it again would read the same files.
pub(crate) struct JudgedCorpus {
    opened: Opened,
    /// Whether a tracked record was a symlink out of its tree before the
    /// proposal joined the corpus.
    had_escaping_records: bool,
}

impl JudgedCorpus {
    /// The report of `judge_proposed`, and the corpus it was judged in.
    pub(crate) fn judge(
        config_path: Option<PathBuf>,
        path: &Path,
        content: String,
    ) -> Result<(CheckReport, JudgedCorpus), Failure> {
        let opened = open_session((&[], &[]), config_path, (None, false), None, None)?;
        let mut corpus = JudgedCorpus {
            had_escaping_records: !opened.session.escaping_records.is_empty(),
            opened,
        };
        let report = corpus.judge_again(path, content)?;
        Ok((report, corpus))
    }

    /// Judges `content` at `path`, the path the corpus was first asked about,
    /// in place of the text judged before.
    pub(crate) fn judge_again(
        &mut self,
        path: &Path,
        content: String,
    ) -> Result<CheckReport, Failure> {
        self.opened.propose(path, Some(content))?;
        let cache_root = self.opened.session.repo_root.clone();
        run_proposal(&mut self.opened, &cache_root, CheckArgs::default())
    }

    /// The corpus with the text judged last in place; `None` where
    /// `Session::open` refuses to read it.
    pub(crate) fn session(&self) -> Option<&Session> {
        (!self.had_escaping_records).then_some(&self.opened.session)
    }
}

/// Runs `check PATHS` in process, as the post-command check does: a named file
/// is examined whether or not git tracks it (`BUG-24`), and nothing is staged.
pub(crate) fn check_paths(
    config_path: Option<PathBuf>,
    paths: Vec<PathBuf>,
) -> Result<CheckReport, Failure> {
    execute(
        config_path,
        CheckArgs {
            paths,
            ..Default::default()
        },
    )
}

/// Why the rules that judge a change were deferred on a run with no diff.
fn why_deferred(scope: &ReportScope, base: Option<&str>) -> String {
    if scope.prospective.is_some() {
        "not the proposed record".to_string()
    } else {
        base.map_or("no --base".to_string(), |b| format!("unchanged since {b}"))
    }
}

/// The report's account of what the run covered; `at` is the commit a
/// proposal was judged against.
fn scope_info(
    session: &Session,
    scope: ReportScope,
    (base, at): (Option<String>, Option<String>),
) -> ScopeInfo {
    ScopeInfo {
        source: if scope.prospective.is_some() {
            urzua_core::report::ScopeSource::Stdin
        } else {
            crate::discovery::scope_source(session.discovered.source)
        },
        base,
        record_types: session.config.record_types.keys().cloned().collect(),
        include_untracked: session.config.discovery.include_untracked,
        untracked_included: session.discovered.untracked_included.len(),
        diff: scope.diff,
        at,
    }
}

/// The flag combinations `check` refuses, before anything is read.
fn reject_flag_conflicts(args: &CheckArgs, config_path: Option<&Path>) -> Result<(), Failure> {
    if args.at.is_some() && args.stdin_path.is_none() {
        return Err(Failure::usage(
            "urzua check --at names the commit a --stdin-path proposal is judged against: it needs --stdin-path",
        ));
    }
    if args.at.is_some() && config_path.is_some() {
        return Err(Failure::usage(
            "urzua check --at reads the configuration from that commit: it cannot be combined with --config",
        ));
    }
    if args.actors_expected && args.base.is_none() {
        return Err(Failure::usage(
            "urzua check --actors-expected marks a --base run that should have an actors file: it needs --base",
        ));
    }
    Ok(())
}

/// The waivers in the records, and the notices reading them owes: an unreadable
/// waiver template and the count of permanent waivers.
fn load_waivers(
    session: &Session,
    notices: &mut Vec<Notice>,
) -> Vec<urzua_core::waiver::Suppression> {
    let mut suppression_type = urzua_core::waiver::SuppressionType::from_config(&session.config);
    // The suppression type's template says what its placeholder text is.
    let template_path = session
        .repo_root
        .join(".urzua/templates")
        .join(format!("{}.md", suppression_type.name));
    let read = urzua_io::read_to_decide(&template_path)
        .and_then(|b| String::from_utf8(b).map_err(std::io::Error::other));
    match read {
        Ok(text) => suppression_type = suppression_type.with_template(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => notices.push(Notice {
            severity: NoticeSeverity::Warning,
            subject: "waiver.template".to_string(),
            message: format!(
                "the waiver template '{}' could not be read ({e}); a Reason still holding the template's text is not recognised as a placeholder",
                template_path.display()
            ),
            detail: None,
        }),
    }
    let waivers = urzua_core::waiver::load_suppressions(&session.records, &suppression_type);
    notices.extend(permanent_waivers_notice(&suppression_type, &waivers));
    waivers
}

pub(crate) fn execute(
    config_path: Option<PathBuf>,
    mut args: CheckArgs,
) -> Result<CheckReport, Failure> {
    reject_flag_conflicts(&args, config_path.as_deref())?;
    let (checkout, at_root) = match args.at.take() {
        Some(rev) => {
            let (checkout, root) = check_out(&rev, &mut args)?;
            (Some(checkout), Some(root))
        }
        None => (None, None),
    };
    let root_hint = match &checkout {
        Some(c) => vec![c.path().to_path_buf()],
        None => args.paths.clone(),
    };
    let mut opened = open_session(
        (&args.paths, &root_hint),
        config_path,
        (
            args.base.as_deref(),
            args.actors.is_some() || args.actors_expected,
        ),
        args.stdin_path.as_deref(),
        args.proposed.take(),
    )?;
    if args.stdin_path.is_none() {
        return run_opened(&mut opened, args);
    }
    // Under `--at` the scope index is the repository's, not the temporary
    // checkout's.
    let cache_root = at_root.unwrap_or_else(|| opened.session.repo_root.clone());
    run_proposal(&mut opened, &cache_root, args)
}

/// Judges the proposal in `opened`. A proposal is judged one record at a time,
/// so it alone keeps the scope index between runs (`MILE-398`), the one of the
/// repository at `cache_root`.
fn run_proposal(
    opened: &mut Opened,
    cache_root: &Path,
    args: CheckArgs,
) -> Result<CheckReport, Failure> {
    let (cache, opened_notice) = crate::scope_cache::open(cache_root);
    let result = run_opened(opened, args);
    let closed_notice = cache.and_then(crate::scope_cache::ScopeCache::close);
    let mut report = result?;
    report
        .notices
        .extend(opened_notice.into_iter().chain(closed_notice));
    Ok(report)
}

/// Checks out the commit `rev` names and points the proposal's path into that
/// checkout, so nothing the run reads comes from the work tree (`MILE-399`).
/// `args.at` becomes the full commit id the report names; the repository's
/// root is returned with the checkout.
fn check_out(
    rev: &str,
    args: &mut CheckArgs,
) -> Result<(urzua_io::CommitCheckout, PathBuf), Failure> {
    let repo_root = crate::discovery::find_repo_root(&[])
        .failing(urzua_core::report::FailureKind::Environment)?;
    let stdin_path = args.stdin_path.as_deref().unwrap_or(Path::new(""));
    let rel = crate::discovery::relative_to_root(&repo_root, stdin_path)
        .failing(urzua_core::report::FailureKind::Usage)?;
    let commit = urzua_io::resolve_commit(&repo_root, rev)
        .map_err(|e| Failure::usage(format!("urzua check --at: {e}")))?;
    let checkout = urzua_io::CommitCheckout::add(&repo_root, &commit)
        .failing(urzua_core::report::FailureKind::Environment)?;
    args.stdin_path = Some(checkout.path().join(rel));
    args.at = Some(commit);
    Ok((checkout, repo_root))
}

/// `check` over a session the caller already opened, with the default scope: the
/// report is of the configuration and records that session holds.
pub(crate) fn execute_on(session: Session) -> Result<CheckReport, Failure> {
    let mut opened = Opened {
        session,
        requested_scopes: Vec::new(),
        changed: None,
        reads: None,
        prospective: None,
    };
    run_opened(&mut opened, CheckArgs::default())
}

fn run_opened(opened: &mut Opened, args: CheckArgs) -> Result<CheckReport, Failure> {
    let prefixes = opened.session.config.name_id_prefixes();
    rules::with_name_id_prefix_list(prefixes, || run_opened_in_scope(opened, args))
}

/// The in-scope records whose id was read from their name (`ADR-112` point 7),
/// `None` when no type declares name ids.
fn name_id_count(session: &Session, scope: &ReportScope) -> Option<usize> {
    if session.config.name_id_prefixes().is_empty() {
        return None;
    }
    let count = session
        .records
        .iter()
        .filter(|r| scope.in_scope.contains(&r.path))
        .filter(|r| r.identity.as_ref().is_some_and(|d| d.name.is_some()))
        .count();
    Some(count)
}

fn attachment_count(session: &Session, scope: &ReportScope) -> Option<usize> {
    if !session.config.declares_folder_records() {
        return None;
    }
    Some(urzua_core::rules::attachments_examined(
        &session.records,
        &session.discovered.paths,
        |p| scope.in_scope.contains(p),
    ))
}

/// Whether a `--base` run compares the work tree with its own last commit.
fn against_head(base: &Option<String>, at: &Option<String>) -> bool {
    at.is_none() && matches!(base.as_deref(), Some("HEAD" | "@"))
}

fn run_opened_in_scope(opened: &mut Opened, args: CheckArgs) -> Result<CheckReport, Failure> {
    let CheckArgs {
        base,
        fail_on,
        form,
        rules: requested_rules,
        actors: actors_path,
        actors_expected,
        added_records,
        at,
        ..
    } = args;
    let actors = actors_path.as_deref().map(read_actors).transpose()?;
    add_records(&mut opened.session, added_records)
        .failing(urzua_core::report::FailureKind::Environment)?;
    let session = &opened.session;
    let selection = validate_selection(&session.config, &requested_rules)?;
    let baseline_commit = resolve_drift_baseline(session, selection.as_deref())?;
    let scope = narrow(
        session,
        std::mem::take(&mut opened.requested_scopes),
        (opened.changed.take(), against_head(&base, &at)),
        opened.prospective.take(),
    )
    .failing(urzua_core::report::FailureKind::Environment)?;
    let (mut context, mut notices) = load_context(session, &scope, selection.as_deref())
        .failing(urzua_core::report::FailureKind::Environment)?;
    let baseline = hold_out_baseline(
        baseline_commit,
        session,
        &scope,
        (&mut context, &mut notices),
    );
    attach_actors(&mut context, actors, actors_expected);
    if let Some(commit) = &at {
        context.tree = format!("commit {commit}");
    }
    notices.extend(session_notices(
        session,
        &scope,
        &context,
        (base.is_some(), selection.as_deref()),
    ));
    let unmatched = unmatched_path_notices(session, &scope);
    let (mut executions, mut findings) = run_rules(&context);
    notices.extend(scope_changed_notices(
        &executions,
        &why_deferred(&scope, base.as_deref()),
    ));
    notices.extend(execution_notices(&session.config, &executions));
    scope_findings(session, &scope, &mut findings);
    let waivers = effective_waivers(session, &context, &mut notices);
    let today = urzua_io::today();
    run_after_scoping(
        &context,
        &scope,
        (&waivers, &today),
        &mut executions,
        &mut findings,
    );
    urzua_core::waiver::apply_suppressions(&mut findings, &waivers, &today);
    let (status, files_examined) = status_and_examined(
        session,
        &scope,
        &executions,
        &findings,
        (&mut notices, !unmatched.is_empty()),
        (base.as_deref(), selection.as_deref()),
    );
    notices.extend(unmatched);
    refuse_what_is_not_committed(opened.reads.as_ref(), session)?;
    let fail_on = fail_on.unwrap_or(context.fail_on);
    // Counted over the same records `files_examined` counts (`BUG-40`). Rules run
    // over the whole corpus because a reference resolves against records outside
    // the scope (`BUG-67`); what is *reported on* is the scope.
    let records_read_by_any_rule = urzua_core::report::records_read_by_any_rule_within(
        &executions,
        &scope.in_scope.iter().map(|p| p.as_path()).collect(),
    );
    Ok(CheckReport {
        as_of: crate::as_of(),
        status,
        files_examined,
        examined: urzua_core::report::Examined {
            files: files_examined,
            name_ids: name_id_count(session, &scope),
            attachments: attachment_count(session, &scope),
        },
        records_read_by_any_rule,
        rules_executed: executions,
        rules_selected: selection,
        scope: scope_info(session, scope, (base, at)),
        baseline,
        blocking: findings.iter().any(|f| f.blocks(fail_on)),
        findings,
        notices,
        fail_on,
        form: form.unwrap_or(session.config.check.form),
    })
}

/// The files with their reason, each reason once with up to five of its files.
fn named_by_reason(found: &[urzua_io::NotAsCommitted]) -> String {
    let mut by_reason: Vec<(&str, Vec<String>)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for f in found {
        let i = *at.entry(&f.why).or_insert(by_reason.len());
        if i == by_reason.len() {
            by_reason.push((&f.why, Vec::new()));
        }
        by_reason[i].1.push(f.path.display().to_string());
    }
    let said = by_reason.iter().map(|(why, paths)| {
        let shown = paths[..paths.len().min(5)].join(", ");
        match paths.len().saturating_sub(5) {
            0 => format!("{shown} ({why})"),
            more => format!("{shown} and {more} more ({why})"),
        }
    });
    said.collect::<Vec<_>>().join("; ")
}

/// Stops a `--base` run that read a file that is not as committed (BUG-319).
/// Asked once, after every reader is done, so it covers whichever of them read it.
fn refuse_what_is_not_committed(
    reads: Option<&urzua_io::Reads>,
    session: &Session,
) -> Result<(), Failure> {
    let Some(reads) = reads else {
        return Ok(());
    };
    let discovered = &session.discovered;
    let missing = discovered
        .staged_deletions
        .iter()
        .chain(&discovered.unstaged_deletions);
    let found = reads
        .not_as_committed(missing, session.records.iter().map(|r| &r.path))
        .failing(FailureKind::Environment)?;
    if found.is_empty() {
        return Ok(());
    }
    let named = named_by_reason(&found);
    Err(Failure::environment(if reads.pushed() {
        format!(
            "with --actors or --actors-expected the run judges a pushed commit, so what it reads has to be as that commit holds it, and an uncommitted edit is refused. Not so here: {named}. Nothing was judged. Commit or undo the edit, and commit or remove a file the commit does not hold; where an attribute in .gitattributes makes the difference, take it off and check the files out again"
        )
    } else {
        format!(
            "a --base run judges what is committed, and what it reads is not as committed here though nobody edited it: {named}. Nothing was judged. Where an attribute in .gitattributes makes the difference, take it off and check the files out again"
        )
    }))
}

/// The notices a run raises from its session, scope and context before any rule
/// runs; `with_base` says whether `--base` was given.
fn session_notices(
    session: &Session,
    scope: &ReportScope,
    context: &Context<'_>,
    (with_base, selection): (bool, Option<&[String]>),
) -> Vec<Notice> {
    let mut notices = untracked_notices(session, scope, &context.drift);
    if scope.prospective.is_none() {
        notices.extend(crate::discovery::temporary_tracked_notice(
            &session.discovered,
        ));
    }
    notices.extend(crate::discovery::grace_notice(
        &context.drift,
        &session.records,
        &session.config,
        &context.back_pointed,
    ));
    notices.extend(harness_key_notices(session.config.harness.as_ref()));
    notices.extend(decider_gate_notices(
        &session.config,
        context,
        (with_base, context.actors.is_some()),
        selection,
    ));
    notices.extend(inapplicable_selection_notices(&session.config, selection));
    notices.extend(symlink_refusal_off_notice(&session.config));
    notices.extend(pin_attestation_off_notice(&session.config));
    notices.extend(super::fix_conflicts::unmerged_records_notice(
        &session.repo_root,
        &session.config,
    ));
    notices
}

/// The declaration a rule that is on only where it exists reads, as a notice
/// names it.
fn declaration_read_by(id: &str) -> &'static str {
    match id {
        rules::RULE_POINTER_TARGET_TYPE => {
            "`targets` on a `pointer_fields` entry or `target_types` on a relation pair"
        }
        rules::RULE_STATUS_REQUIRED_FIELD_MISSING => "`statuses.require`",
        rules::RULE_STATUS_FORBIDDEN_FIELD_PRESENT => "`statuses.forbid`",
        rules::RULE_STATUS_DELIVERY_AGREEMENT
        | rules::RULE_STATUS_DONE_ITEMS_SHAPE
        | rules::RULE_STATUS_WAIVED_ITEM_STALE => "`statuses.delivery.items`",
        rules::RULE_RELATION_SUPERSESSION_STATUS => "`statuses.superseded`",
        rules::RULE_FIELD_VALUE_FORMAT => "`field_formats`",
        rules::RULE_SCHEDULE_PAST_TARGET => "`schedule.target`",
        rules::RULE_SCHEDULE_PRIORITY_MISSING => "`schedule.require_priority`",
        rules::RULE_SCHEDULE_PRIORITY_CAP => "`schedule.max_in`",
        _ => "`field_values`",
    }
}

/// A selected rule that is on only where its declaration exists, in a
/// configuration without it, runs as `not-enabled` like an unselected one, and
/// the run says why. When no selected rule applies the report is left as it
/// was before such rules existed.
fn inapplicable_selection_notices(config: &Config, selection: Option<&[String]>) -> Vec<Notice> {
    let Some(selected) = selection else {
        return Vec::new();
    };
    let inapplicable: Vec<&String> = selected
        .iter()
        .filter(|id| {
            !config.rules.contains_key(id.as_str())
                && urzua_core::rules::default_on(id).is_some_and(|d| d.applies.is_some())
                && rules::effective_level(config, id) == RuleLevel::Off
        })
        .collect();
    if inapplicable.len() == selected.len() {
        return Vec::new();
    }
    inapplicable
        .into_iter()
        .map(|id| {
            let key = declaration_read_by(id);
            Notice {
                severity: NoticeSeverity::Info,
                subject: id.clone(),
                message: format!(
                    "the selected rule {id} does not apply to this configuration and is not run: it is on only where {key} is declared, and nothing declares it"
                ),
                detail: None,
            }
        })
        .collect()
}

/// A configuration that turns the symlink refusal off is told so on every run:
/// a record may then be read through a link from where no gate looks (SPEC-2).
fn symlink_refusal_off_notice(config: &Config) -> Option<Notice> {
    let id = rules::RULE_IDENTITY_RECORD_SYMLINK_ESCAPES;
    (rules::effective_level(config, id) == RuleLevel::Off).then(|| Notice {
        severity: NoticeSeverity::Warning,
        subject: id.to_string(),
        message: format!(
            "{id} is off: a record file that is a symlink is read through the link, \
             so its content can live at a path no gate on a record directory sees"
        ),
        detail: None,
    })
}

/// The level `rule` runs at, for the default-on rules that compare a record with
/// its merge-base copy: on a `--base` run the
/// stricter of the head's and the base revision's (its declared level, or the
/// default-on level when its config declares none), so a pull request cannot
/// turn the rule off or lower it in the change it judges. An info notice says
/// when the base's level applies. Without a base, or when the base has no
/// config, the head's.
fn base_rule_level(
    session: &Session,
    rule: &str,
    changes: Option<&urzua_io::GitChanges>,
    notices: &mut Vec<Notice>,
) -> RuleLevel {
    use urzua_core::authority::BaseGate;
    let head = rules::effective_level(&session.config, rule);
    let Some(changes) = changes else {
        return head;
    };
    // The base's configuration at the path the base used: the default path,
    // else the `--config` path if the base had a file there, so moving the
    // file in the pull request does not lift the base's level.
    let root = &session.repo_root;
    let files = [
        crate::discovery::default_config_path(root),
        session.config_path.clone(),
    ];
    let undeclared = rules::default_on(rule).map_or(RuleLevel::Off, |d| d.level);
    let found =
        files.iter().find_map(
            |file| match crate::base_config::read(session, file, changes) {
                BaseConfig::At(text) | BaseConfig::Instead { text, .. } => Some(Some(text)),
                BaseConfig::Unreadable(_) | BaseConfig::Unchanged => Some(None),
                BaseConfig::Absent | BaseConfig::Outside | BaseConfig::LedOut(_) => None,
            },
        );
    let Some(text) = found else {
        let mut candidates: Vec<PathBuf> = Vec::new();
        for name in files
            .iter()
            .flat_map(|file| crate::repo_path::config_names(root, file))
        {
            if !candidates.contains(&name) {
                candidates.push(name);
            }
        }
        notices.push(Notice {
            severity: NoticeSeverity::Info,
            subject: rule.to_string(),
            message: format!(
                "the base revision has no configuration at {}: the head's level applies to {rule}",
                candidates
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
            detail: None,
        });
        return head;
    };
    // A base that has a configuration it cannot show is held to the default.
    let base = match text.map(|t| BaseGate::from_config_text(Some(&t), rule)) {
        None => undeclared,
        Some(Ok(gate)) => gate.rule.map_or(undeclared, |s| s.level),
        Some(Err(_)) => return head,
    };
    if base > head {
        notices.push(Notice {
            severity: NoticeSeverity::Info,
            subject: rule.to_string(),
            message: format!(
                "{rule} is '{}' at the base revision and '{}' here: the base's level applies to this change",
                base.as_str(),
                head.as_str()
            ),
            detail: None,
        });
    }
    head.max(base)
}

/// `config` with `rule` at `level` when that is above the head's own.
fn hold_level(
    gate_config: Option<Config>,
    head: &Config,
    rule: &str,
    level: RuleLevel,
) -> Option<Config> {
    let current = gate_config.as_ref().unwrap_or(head);
    if rules::effective_level(current, rule) >= level {
        return gate_config;
    }
    let mut adjusted = gate_config.unwrap_or_else(|| head.clone());
    let mut setting = adjusted.rules.get(rule).cloned().unwrap_or_default();
    setting.level = level;
    adjusted.rules.insert(rule.to_string(), setting);
    Some(adjusted)
}

/// A configuration that turns the pin attestation rule off is told so on every
/// run: a pin can then be changed by hand with no row and no reason (SPEC-2).
fn pin_attestation_off_notice(config: &Config) -> Option<Notice> {
    let id = rules::RULE_DIFF_PIN_CHANGED_UNATTESTED;
    (rules::effective_level(config, id) == RuleLevel::Off).then(|| Notice {
        severity: NoticeSeverity::Warning,
        subject: id.to_string(),
        message: format!(
            "{id} is off: a pull request can change an evidence pin by hand, with no revision-log row and no reason"
        ),
        detail: None,
    })
}

/// Holds the drift a `drift_baseline` names out of `context` and discloses it
/// in `notices`; `None` when no baseline applies to this run.
fn hold_out_baseline(
    resolved: Option<(String, String)>,
    session: &Session,
    scope: &ReportScope,
    (context, notices): (&mut Context<'_>, &mut Vec<Notice>),
) -> Option<BaselineInfo> {
    let (git_ref, commit) = resolved?;
    let known_problems = context.drift.git_problems.len();
    let split = crate::discovery::apply_drift_baseline(
        &mut context.drift,
        &session.repo_root,
        &session.config,
        &commit,
    );
    // A git failure met while attributing drift is disclosed like any other.
    notices.extend(crate::discovery::drift_notices(
        false,
        &context.drift.git_problems[known_problems..],
    ));
    notices.extend(baseline_notices(
        &git_ref,
        &commit,
        &split,
        scope.whole_corpus(),
    ));
    Some(baseline_info(git_ref, commit, &split))
}

/// Notice subject for the drift a `drift_baseline` holds out of the gate.
const NOTICE_DRIFT_BASELINED: &str = "embodiment-drift-baselined";

/// Notice subject for a baseline that holds out nothing.
const NOTICE_DRIFT_BASELINE_UNUSED: &str = "embodiment-drift-baseline-unused";

/// The records a notice or the report names; the count says the rest.
const BASELINE_RECORDS_SHOWN: usize = 20;

/// The ref and commit of `embodiment.consistency`'s `drift_baseline`, when the
/// rule is on, declares one and the run reaches it. A ref that names no commit
/// stops the run (`MILE-49`): a baseline that cannot be read must never read as
/// "no pre-existing drift", which would put the whole backlog back on the gate.
fn resolve_drift_baseline(
    session: &Session,
    selection: Option<&[String]>,
) -> Result<Option<(String, String)>, Failure> {
    let Some(consistency) = enabled_setting(&session.config, rules::RULE_EMBODIMENT_CONSISTENCY)
    else {
        return Ok(None);
    };
    let Some(baseline) = consistency.drift_baseline.as_ref() else {
        return Ok(None);
    };
    if !selection_wants(selection, &[rules::RULE_EMBODIMENT_CONSISTENCY]) {
        return Ok(None);
    }
    let git_ref = baseline.git_ref.trim().to_string();
    match urzua_io::resolve_baseline_commit(&session.repo_root, &git_ref) {
        Ok(commit) => Ok(Some((git_ref, commit))),
        Err(e) => Err(Failure::config(format!(
            "{}.drift_baseline.ref: {e}; fix the ref or remove drift_baseline (a shallow clone may lack the commit: fetch full history)",
            rules::RULE_EMBODIMENT_CONSISTENCY
        ))),
    }
}

fn baseline_info(
    git_ref: String,
    commit: String,
    split: &crate::discovery::BaselineSplit,
) -> urzua_core::report::BaselineInfo {
    urzua_core::report::BaselineInfo {
        git_ref,
        commit,
        pre_existing: split.pre_existing.len(),
        pre_existing_records: split
            .pre_existing
            .iter()
            .take(BASELINE_RECORDS_SHOWN)
            .map(|p| p.display().to_string())
            .collect(),
        introduced: split.introduced.len(),
    }
}

/// The info notice for pre-existing drift held out of the gate, or, when none
/// is held out on a whole-corpus run, the nudge to remove the baseline. A scoped
/// run proves nothing about the rest of the corpus, so it gives no nudge.
fn baseline_notices(
    git_ref: &str,
    commit: &str,
    split: &crate::discovery::BaselineSplit,
    whole_corpus: bool,
) -> Option<Notice> {
    let n = split.pre_existing.len();
    let mut detail = std::collections::BTreeMap::new();
    detail.insert("ref".to_string(), DetailValue::Text(git_ref.to_string()));
    detail.insert("commit".to_string(), DetailValue::Text(commit.to_string()));
    if n == 0 {
        if !whole_corpus {
            return None;
        }
        return Some(Notice {
            severity: NoticeSeverity::Info,
            subject: NOTICE_DRIFT_BASELINE_UNUSED.to_string(),
            message: format!(
                "drift_baseline '{git_ref}' holds out no drift: no record's drift predates it, so the baseline can be removed from {}",
                rules::RULE_EMBODIMENT_CONSISTENCY
            ),
            detail: Some(detail),
        });
    }
    detail.insert("count".to_string(), DetailValue::Text(n.to_string()));
    detail.insert(
        "records".to_string(),
        DetailValue::List(
            split
                .pre_existing
                .iter()
                .take(BASELINE_RECORDS_SHOWN)
                .map(|p| p.display().to_string())
                .collect(),
        ),
    );
    Some(Notice {
        severity: NoticeSeverity::Info,
        subject: NOTICE_DRIFT_BASELINED.to_string(),
        message: format!(
            "{n} record{} drifted before drift_baseline '{git_ref}' ({}) and {} not reported as drift; drift introduced since it is",
            if n == 1 { "" } else { "s" },
            &commit[..commit.len().min(12)],
            if n == 1 { "is" } else { "are" },
        ),
        detail: Some(detail),
    })
}

/// One warning notice per key the `harness` configuration carries that this
/// build does not read (`ADR-89` amendment of 2026-11-07: reported, not an
/// error). Each names where the key sits (`subject`), the key, and the nearest
/// valid key when one is close, as `detail` fields a reader can branch on.
fn harness_key_notices(harness: Option<&urzua_core::harness::HarnessDecl>) -> Vec<Notice> {
    let Some(harness) = harness else {
        return Vec::new();
    };
    harness
        .unknown_keys
        .iter()
        .map(|u| {
            let hint = u
                .nearest
                .as_ref()
                .map(|n| format!("; did you mean '{n}'?"))
                .unwrap_or_default();
            let mut detail = std::collections::BTreeMap::new();
            detail.insert("key".to_string(), DetailValue::Text(u.key.clone()));
            if let Some(n) = &u.nearest {
                detail.insert("nearest".to_string(), DetailValue::Text(n.clone()));
            }
            detail.insert("valid".to_string(), DetailValue::List(u.valid.clone()));
            Notice {
                severity: NoticeSeverity::Warning,
                subject: u.subject.clone(),
                message: format!(
                    "{} has the key '{}', which this build does not read{hint} (it reads: {}); the setting has no effect",
                    u.subject,
                    u.key,
                    u.valid.join(", ")
                ),
                detail: Some(detail),
            }
        })
        .collect()
}

/// What the untracked-records option owes the reader (`ADR-92`). Without it, one
/// info notice naming the untracked records under a declared directory that the
/// run did not examine; with it, one counting the included records whose
/// `Realized-by` locator drift could not judge for want of history. Neither is
/// emitted for a proposed record (`--stdin-path`), which is judged alone.
fn untracked_notices(
    session: &Session,
    scope: &ReportScope,
    drift: &crate::discovery::DriftedRecords,
) -> Vec<Notice> {
    if scope.prospective.is_some() {
        return Vec::new();
    }
    if session.config.discovery.include_untracked {
        return crate::discovery::no_history_notice(&drift.no_history)
            .into_iter()
            .collect();
    }
    let skipped =
        match crate::discovery::untracked_record_files(&session.repo_root, &session.config) {
            Ok(listed) => listed,
            Err(e) => {
                return vec![Notice {
                    severity: NoticeSeverity::Warning,
                    subject: crate::discovery::NOTICE_UNTRACKED_SKIPPED.to_string(),
                    message: format!("could not list the untracked records: {e}"),
                    detail: None,
                }]
            }
        };
    // A record named on argv was examined, and one outside the requested paths
    // was never in question.
    let skipped: Vec<PathBuf> = skipped
        .into_iter()
        .filter(|p| !session.discovered.paths.contains(p))
        .filter(|p| scope.requested.is_empty() || scope.requested.iter().any(|r| p.starts_with(r)))
        .collect();
    crate::discovery::skipped_untracked_notice(&skipped)
        .into_iter()
        .collect()
}

// ADR-80 (amendment 2026-11-08): a declared ignore marker's excused lines are counted, never hidden.
/// One info notice per rule whose declared `ignore_marker` excused lines this
/// run, so an adopter reads how much a marker is hiding (`ADR-80`).
fn excused_line_notices(executions: &[RuleExecution]) -> Vec<Notice> {
    executions
        .iter()
        .filter_map(|e| {
            let excused = e.population.as_ref()?.excused_lines();
            (excused > 0).then(|| Notice {
                severity: NoticeSeverity::Info,
                subject: e.rule.clone(),
                message: format!(
                    "ignore_marker -- {excused} line{} excused from this rule; a line carrying the declared marker is neither reported nor counted as evidence",
                    if excused == 1 { "" } else { "s" }
                ),
                detail: None,
            })
        })
        .collect()
}

/// The most `file:line` entries an unread-marker notice lists.
const UNREAD_MARKERS_LISTED: usize = 20;

/// One info notice per back-pointer rule that found marker lines naming an id it
/// cannot read while `unread_markers` is undeclared (`ADR-101`: never silent,
/// and nothing changes for a configuration written before the option).
fn unread_marker_notices(executions: &[RuleExecution]) -> Vec<Notice> {
    executions
        .iter()
        .filter(|e| !e.unread_markers.is_empty())
        .map(|e| {
            let mut lines = e.unread_markers.clone();
            lines.sort();
            let total = lines.len();
            let more = total.saturating_sub(UNREAD_MARKERS_LISTED);
            lines.truncate(UNREAD_MARKERS_LISTED);
            let tail = if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            };
            Notice {
                severity: NoticeSeverity::Info,
                subject: e.rule.clone(),
                message: format!(
                    "unread_markers -- {total} marker line(s) name an id this rule cannot read, so they are no evidence and cite no checked record: {}{tail}; declare `unread_markers: report` on this rule to make them findings",
                    lines.join(", ")
                ),
                detail: None,
            }
        })
        .collect()
}

// ADR-90: a rule that declares scope: changed says how many slots it did not judge, and why.
/// One info notice per rule that declared `scope: changed` and left slots
/// unjudged (`ADR-90`): the rule, the option, how many slots and why. Without
/// it a plain `check` would show a nudge rule examining nothing with no cause.
fn scope_changed_notices(executions: &[RuleExecution], why: &str) -> Vec<Notice> {
    let mut notices: Vec<Notice> = executions
        .iter()
        .filter(|e| !rules::PATH_SCOPED_SOURCE_RULES.contains(&e.rule.as_str()))
        .filter_map(|e| {
            let deferred = e.population.as_ref()?.deferred_by_scope();
            (deferred > 0).then(|| Notice {
                severity: NoticeSeverity::Info,
                subject: e.rule.clone(),
                message: format!(
                    "scope: changed -- {deferred} slot{} not judged ({why}); this rule judges only the records a --base diff adds or changes",
                    if deferred == 1 { "" } else { "s" }
                ),
                detail: None,
            })
        })
        .collect();
    notices.extend(source_scope_notices(executions));
    notices
}

/// One info notice per source-reading rule that a path scope left files unread
/// for (`MILE-207`): how many of the files under its declared paths it did not
/// read, and why, so a rule that read little is not read as one that found
/// little.
fn source_scope_notices(executions: &[RuleExecution]) -> Vec<Notice> {
    executions
        .iter()
        .filter(|e| rules::PATH_SCOPED_SOURCE_RULES.contains(&e.rule.as_str()))
        .filter_map(|e| {
            let p = e.population.as_ref()?;
            let (deferred, eligible) = (p.deferred_by_scope(), p.eligible());
            (deferred > 0).then(|| Notice {
                severity: NoticeSeverity::Info,
                subject: e.rule.clone(),
                message: format!(
                    "path scope -- {deferred} of {eligible} source file{} under back_pointer_paths not judged: \
                     this run judges the files under the requested paths, and the source comments that cite a record in scope; \
                     a run with no path argument reads them all",
                    if eligible == 1 { "" } else { "s" }
                ),
                detail: None,
            })
        })
        .collect()
}

// Implements: ADR-86 (the report counts permanent waivers by category)
/// The permanent waivers in effect, counted by category (`ADR-86`), when the
/// suppression type declares `permanent`. Said on every run, including with
/// none: a repository that governs permanence is shown how much of it there
/// is, and a run that found nothing is distinguishable from one that did not
/// look. Counted over the whole corpus, whatever the scope of the run, so the
/// number does not change with the paths asked about.
fn permanent_waivers_notice(
    suppression_type: &urzua_core::waiver::SuppressionType,
    waivers: &[urzua_core::waiver::Suppression],
) -> Option<Notice> {
    suppression_type.permanent.as_ref()?;
    let mut by_category: std::collections::BTreeMap<&str, usize> = Default::default();
    for category in waivers.iter().filter_map(|w| w.permanent_category()) {
        *by_category.entry(category).or_default() += 1;
    }
    let total: usize = by_category.values().sum();
    let plural = if total == 1 { "" } else { "s" };
    let breakdown = if by_category.is_empty() {
        String::new()
    } else {
        let parts: Vec<String> = by_category
            .iter()
            .map(|(category, n)| format!("{category}: {n}"))
            .collect();
        format!(" ({})", parts.join(", "))
    };
    Some(Notice {
        severity: NoticeSeverity::Info,
        subject: crate::NOTICE_PERMANENT_WAIVERS.to_string(),
        message: format!("{total} permanent waiver{plural} in effect{breakdown}"),
        detail: None,
    })
}

/// A `--base` that could not be diffed against, with the command that fixes
/// the cause when there is one: fetching a ref of a configured remote that is
/// not here, or the history a shallow clone lacks. A ref whose first segment is
/// no remote (a local `feat/x`) gets none: nothing here can create it.
fn base_failure(repo_root: &Path, e: urzua_io::DiscoveryError) -> Failure {
    use urzua_core::report::NextAction;
    let message = e.to_string();
    match &e {
        urzua_io::DiscoveryError::UnresolvedRef { base } => {
            let remotes = urzua_io::git_remotes(repo_root);
            match base
                .strip_prefix("refs/remotes/")
                .unwrap_or(base)
                .split_once('/')
                .filter(|(r, b)| !b.is_empty() && remotes.iter().any(|x| x == r))
            {
                Some((remote, branch)) => Failure::with_next(
                    FailureKind::Environment,
                    message,
                    NextAction::runs_as_printed(
                        ["git", "fetch", remote, branch],
                        format!("fetches {branch} from {remote}, so --base {base} resolves"),
                    ),
                ),
                None => Failure::environment(message),
            }
        }
        urzua_io::DiscoveryError::ShallowClone { .. } => Failure::with_next(
            FailureKind::Environment,
            message,
            NextAction::runs_as_printed(
                ["git", "fetch", "--unshallow"],
                "fetches the history a shallow clone lacks, so the merge base can be found",
            ),
        ),
        _ => Failure::environment(message),
    }
}

/// Stage 1a: discovery, with argv paths overriding it (SPEC-2, BUG-24) and
/// `--base` computing the changed set against the full tracked set.
fn open_session(
    (paths, root_hint): (&[PathBuf], &[PathBuf]),
    config_path: Option<PathBuf>,
    (base, pushed): (Option<&str>, bool),
    stdin_path: Option<&Path>,
    proposed: Option<String>,
) -> Result<Opened, Failure> {
    let mut requested_scopes = Vec::new();
    let mut changed = None;
    let mut reads = None;
    let named = config_path.clone();
    let session = Session::open_with(root_hint, config_path, |repo_root, _config, discovered| {
        let config_file = named.unwrap_or_else(|| crate::discovery::default_config_path(repo_root));
        requested_scopes = crate::discovery::relative_scopes(repo_root, paths)
            .failing(urzua_core::report::FailureKind::Usage)?;
        if !requested_scopes.is_empty() {
            // What git tracks or has staged. A record the option included is
            // not in it, so a file named on argv keeps its `BUG-24` treatment
            // whatever the option (`ADR-92` clause 5).
            let tracked: Vec<PathBuf> = discovered
                .paths
                .iter()
                .filter(|p| !discovered.untracked_included.contains(*p))
                .cloned()
                .collect();
            let extra =
                crate::discovery::resolve_argv_overrides(repo_root, &requested_scopes, &tracked)
                    .failing(urzua_core::report::FailureKind::Usage)?;
            // The diff lists tracked paths, and the included untracked records
            // are added to it below, so only a named file the option would not
            // include could never be examined: refusing is the alternative to
            // dropping it in silence (`BUG-24`'s failure shape).
            if base.is_some()
                && extra
                    .iter()
                    .any(|p| !discovered.untracked_included.contains(p))
            {
                return Err(Failure::usage(
                    "--base cannot be combined with a named file git does not track; \
                 drop --base or track the file",
                ));
            }
            if !extra.is_empty() {
                discovered.paths.extend(extra);
                discovered.paths.sort();
                discovered.paths.dedup();
                discovered.source = urzua_io::DiscoverySource::Argv;
            }
        }
        if let Some(base) = base {
            let mut changes = urzua_io::changed_paths_since(repo_root, base)
                .map_err(|e| base_failure(repo_root, e))?;
            // An included untracked record has no merge-base copy: it is new
            // by definition, so the diff rules judge it as an addition
            // (`ADR-92` clause 6).
            changes.add_untracked(&discovered.untracked_included);
            let mut watch = urzua_io::Reads::watch(repo_root, &mut changes, pushed)
                .failing(FailureKind::Environment)?;
            for name in crate::repo_path::config_names(repo_root, &config_file) {
                watch.configuration(&name);
            }
            reads = Some(watch);
            changed = Some(changes);
            discovered.source = urzua_io::DiscoverySource::GitDiff;
        }
        Ok(())
    })?;
    let mut opened = Opened {
        session,
        requested_scopes,
        changed,
        reads,
        prospective: None,
    };
    if let Some(p) = stdin_path {
        opened.propose(p, proposed)?;
    }
    Ok(opened)
}

/// Puts records that exist only in memory into the session, as `propose` does
/// for one, without narrowing what the run reports on.
fn add_records(session: &mut Session, added: Vec<(PathBuf, String)>) -> Result<(), String> {
    if added.is_empty() {
        return Ok(());
    }
    for (rel, content) in added {
        let record = crate::discovery::parse_prospective_record(&session.config, &rel, &content)?;
        session.records.retain(|r| r.path != rel);
        session.records.push(record);
        session.full_text.insert(rel.clone(), content);
        if !session.discovered.paths.contains(&rel) {
            session.discovered.paths.push(rel);
        }
    }
    session.discovered.paths.sort();
    Ok(())
}

/// Reads the proposed content from stdin and puts it in the session in place of
/// the record's on-disk copy, adding the record (and its path) when the file
/// does not exist yet. A path no record type governs is a could-not-run.
fn propose(
    session: &mut Session,
    stdin_path: &Path,
    proposed: Option<String>,
) -> Result<Prospective, String> {
    let rel = crate::discovery::relative_to_root(&session.repo_root, stdin_path)?;
    let content = match proposed {
        Some(content) => content,
        None => {
            let mut content = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut content)
                .map_err(|e| format!("could not read the proposed content from stdin: {e}"))?;
            content
        }
    };
    let record = crate::discovery::parse_prospective_record(&session.config, &rel, &content)?;
    session.records.retain(|r| r.path != rel);
    session.records.push(record);
    session.full_text.insert(rel.clone(), content.clone());
    if !session.discovered.paths.contains(&rel) {
        session.discovered.paths.push(rel.clone());
        session.discovered.paths.sort();
        // A link git does not track yet is still where the edit would write.
        if rules::effective_level(&session.config, rules::RULE_IDENTITY_RECORD_SYMLINK_ESCAPES)
            != RuleLevel::Off
        {
            let found = crate::discovery::escaping_records(
                &session.repo_root,
                std::slice::from_ref(&rel),
                &HashSet::new(),
                &session.config,
            );
            session
                .escaping_records
                .extend(found.into_iter().filter(|e| e.path == rel));
        }
    }
    Ok(Prospective { path: rel, content })
}

/// Stage 1b: the records the run reports on. A diff run examines the changed
/// records and every record a change reaches, not the changed files alone
/// (`MILE-123`).
fn narrow(
    session: &Session,
    requested: Vec<PathBuf>,
    (changed, base_is_head): (Option<urzua_io::GitChanges>, bool),
    prospective: Option<Prospective>,
) -> Result<ReportScope, String> {
    let mut scoped = scope_to_requested_paths(&session.discovered.paths, &requested);
    let mut diff = None;
    let mut reached_before_narrowing = 0usize;
    if let Some(changes) = &changed {
        let examination = crate::diff_scope::examine(
            &session.repo_root,
            &session.config,
            &session.config_path,
            &session.records,
            changes,
        )?;
        reached_before_narrowing = examination.examined.len();
        scoped.retain(|p| examination.examined.contains(p));
        let mut scope = examination.scope;
        let kept: HashSet<&Path> = scoped.iter().map(|p| p.as_path()).collect();
        scope.dependents.retain(|d| kept.contains(Path::new(d)));
        diff = Some(scope);
    }
    Ok(ReportScope {
        requested,
        changed,
        diff,
        in_scope: scoped.into_iter().collect(),
        reached_before_narrowing,
        prospective,
        base_is_head,
    })
}

/// A `claim_paths` entry that is absent is a `Notice` (the rule has no input);
/// one that is actively wrong aborts. Either is visible, where a silent
/// `ran` with zero findings read as a clean corpus (`BUG-56`).
fn claim_path_notices(repo_root: &Path, opts: &rules::ClaimOpts) -> Result<Vec<Notice>, String> {
    let mut notices = Vec::new();
    // Both sides canonicalised: the repo root may itself reach through a link
    // (macOS `/tmp`).
    let root = repo_root
        .canonicalize()
        .unwrap_or_else(|_| repo_root.to_path_buf());
    for prefix in &opts.claim_paths {
        let resolved = repo_root.join(prefix).canonicalize();
        match &resolved {
            // Only `NotFound` is absence: git keeps no empty directory, so
            // `.changeset` ceases to exist when a release consumes its last
            // fragment. `PermissionDenied` is not absence and must not read
            // as it (`BUG-56`).
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: rules::RULE_CLAIM_STATUS_AGREEMENT.to_string(),
                message: format!(
                    "claim.status-agreement: claim_paths entry '{prefix}' does not exist -- the rule has no input"
                ),
                detail: None,
            }),
            Err(e) => {
                return Err(format!(
                    "claim.status-agreement: claim_paths entry '{prefix}' could not be read: {e}"
                ))
            }
            Ok(r) if !r.is_dir() => {
                return Err(format!(
                    "claim.status-agreement: claim_paths entry '{prefix}' is not a directory"
                ))
            }
            // A link is followed where it stays inside the repository
            // (`BUG-69`, `BUG-80`).
            Ok(r) if !path_is_inside_repo(&root, r) => {
                return Err(format!(
                    "claim.status-agreement: claim_paths entry '{prefix}' resolves outside the repository"
                ))
            }
            Ok(_) => {}
        }
    }
    Ok(notices)
}

/// Drift and claim ages cost several `git` subprocesses per `Realized-by`
/// record, so they are computed only when `embodiment.consistency` will read
/// them (`BUG-115`).
///
/// A proposed record (`--stdin-path`) is the only one reported on, so only it
/// is computed, from its proposed content (`MILE-191`, as `fix --stdin-path`).
fn load_drift(
    session: &Session,
    scope: &ReportScope,
    blame: &urzua_io::BlameCache,
) -> (crate::discovery::DriftedRecords, HashMap<PathBuf, u64>) {
    let (repo_root, config) = (&session.repo_root, &session.config);
    if enabled_setting(config, rules::RULE_EMBODIMENT_CONSISTENCY).is_none() {
        return (Default::default(), HashMap::new());
    }
    let prospective = scope.prospective.as_ref();
    // Under a path or diff scope only the records in scope are reported on, and
    // a record's drift reaches no other record's finding, so the others are not
    // blamed: that history is most of a run's cost.
    let only: Vec<urzua_core::record::Record> = match prospective {
        Some(p) => session
            .records
            .iter()
            .filter(|r| r.path == p.path)
            .cloned()
            .collect(),
        None if !scope.whole_corpus() => session
            .records
            .iter()
            .filter(|r| scope.in_scope.contains(&r.path))
            .cloned()
            .collect(),
        None => Vec::new(),
    };
    let records = if prospective.is_some() || !scope.whole_corpus() {
        only.as_slice()
    } else {
        session.records.as_slice()
    };
    let now = urzua_io::now_unix();
    let mut drift = match prospective {
        Some(p) => crate::discovery::compute_drifted_records_at(
            repo_root,
            records,
            config,
            now,
            Some(&p.content),
            blame,
        ),
        None => crate::discovery::compute_drifted_records_at(
            repo_root, records, config, now, None, blame,
        ),
    };
    let (ages, problems) = crate::discovery::compute_claim_ages(records, config, now, blame);
    for problem in problems {
        if !drift.git_problems.contains(&problem) {
            drift.git_problems.push(problem);
        }
    }
    (drift, ages)
}

/// `embodiment.claim-expired`'s measures for the records the run reports on
/// (`ADR-97`): under a path or diff scope the others are not blamed, and a
/// proposed record (`--stdin-path`) has no commit for its line to be dated by.
fn load_claim_measures(
    session: &Session,
    scope: &ReportScope,
    blame: &urzua_io::BlameCache,
    notices: &mut Vec<Notice>,
) -> (HashMap<PathBuf, i64>, HashMap<PathBuf, u64>) {
    let config = &session.config;
    let only: Vec<urzua_core::record::Record>;
    let records: &[urzua_core::record::Record] = if let Some(p) = scope.prospective.as_ref() {
        only = session
            .records
            .iter()
            .filter(|r| r.path == p.path)
            .cloned()
            .collect();
        &only
    } else if !scope.whole_corpus() {
        only = session
            .records
            .iter()
            .filter(|r| scope.in_scope.contains(&r.path))
            .cloned()
            .collect();
        &only
    } else {
        session.records.as_slice()
    };
    let measures =
        crate::discovery::compute_claim_measures(records, config, urzua_io::now_unix(), blame);
    notices.extend(crate::discovery::drift_notices(false, &measures.problems));
    (measures.line_times, measures.seeds)
}

/// Whether a run with this `--rules` selection (`None`: every enabled rule) runs
/// any of `ids`.
fn selection_wants(selection: Option<&[String]>, ids: &[&str]) -> bool {
    selection.is_none_or(|s| s.iter().any(|r| ids.contains(&r.as_str())))
}

/// The files a run reads for the rules that judge them: claims, published
/// files, index artifacts, the override log and the back-pointer sources.
struct SourceInputs {
    claims: Vec<(String, String)>,
    trailer_claims: Vec<(String, String)>,
    published_files: Vec<rules::PublishedFile>,
    boundaries: Vec<rules::ResolvedBoundary>,
    ignore_marker: Option<String>,
    index_artifacts: Vec<rules::IndexArtifact>,
    override_log: Option<rules::OverrideLog>,
    back_pointer_sources: Option<rules::BackPointerSources>,
    decision_gate_sources: Option<rules::BackPointerSources>,
    code_citation_sources: Option<rules::BackPointerSources>,
    document_sources: Option<rules::BackPointerSources>,
}

/// The claims the declared commit trailers make on the `--base` range. Without
/// `trailers` declared no commit message is read; declared without `--base`,
/// there is no range, and a notice says nothing was read.
fn read_trailer_claims(
    session: &Session,
    scope: &ReportScope,
    opts: Option<&rules::ClaimOpts>,
    notices: &mut Vec<Notice>,
) -> Vec<(String, String)> {
    let Some(opts) = opts.filter(|o| !o.trailers.is_empty()) else {
        return Vec::new();
    };
    let subject = rules::RULE_CLAIM_STATUS_AGREEMENT.to_string();
    let notice = |severity, message: String| Notice {
        severity,
        subject: subject.clone(),
        message,
        detail: None,
    };
    let Some(changes) = scope.changed.as_ref() else {
        notices.push(notice(
            NoticeSeverity::Info,
            "`trailers` is declared, but no --base range was given, so no commit message was read"
                .to_string(),
        ));
        return Vec::new();
    };
    match urzua_io::commit_trailers_since(&session.repo_root, &changes.merge_base) {
        Ok(commits) => {
            let commits: Vec<rules::CommitTrailers> = commits
                .into_iter()
                .map(|(commit, trailers)| rules::CommitTrailers { commit, trailers })
                .collect();
            let claims = rules::trailer_claims(&commits, &opts.trailers);
            notices.push(notice(
                NoticeSeverity::Info,
                format!(
                    "read {} commit(s) since {}: {} commit trailer claim(s)",
                    commits.len(),
                    changes.merge_base,
                    claims.len()
                ),
            ));
            claims
        }
        Err(e) => {
            notices.push(notice(
                NoticeSeverity::Warning,
                format!(
                    "could not read the commits since {}: {e}",
                    changes.merge_base
                ),
            ));
            Vec::new()
        }
    }
}

/// Stage 2a: read the source files the rules are handed.
fn read_source_inputs(
    session: &Session,
    scope: &ReportScope,
    selection: Option<&[String]>,
    notices: &mut Vec<Notice>,
) -> Result<SourceInputs, String> {
    let (repo_root, config, discovered) =
        (&session.repo_root, &session.config, &session.discovered);
    // A `--rules` selection reads only what its rules read: the source files
    // under `back_pointer_paths` and the published boundary files are most of a
    // narrow run's cost on a large tree, and a rule that was not selected
    // never looks at them.
    let wanted = |ids: &[&str]| selection_wants(selection, ids);

    let claim_opts =
        config.enabled_rule_opts::<rules::ClaimOpts>(rules::RULE_CLAIM_STATUS_AGREEMENT);
    if let Some(opts) = &claim_opts {
        notices.extend(claim_path_notices(repo_root, opts)?);
    }
    let claims = read_claim_files(
        repo_root,
        claim_opts.as_ref().map_or(&[][..], |o| &o.claim_paths),
    )?;
    if let Some(opts) = &claim_opts {
        notices.extend(rules::claim_field_notices(&claims, opts));
    }
    let trailer_claims = read_trailer_claims(session, scope, claim_opts.as_ref(), notices);

    let boundary_opts: rules::PublishedPathOpts = config
        .enabled_rule_opts(rules::RULE_BOUNDARY_PUBLISHED_PATH_REFERENCE)
        .unwrap_or_default();
    let boundary_paths: Vec<String> = boundary_opts
        .boundaries
        .iter()
        .flat_map(|b| b.paths.iter().cloned())
        .collect();
    let published_files = if wanted(&[rules::RULE_BOUNDARY_PUBLISHED_PATH_REFERENCE]) {
        crate::discovery::read_files_matching(
            repo_root,
            discovered,
            &boundary_paths,
            rules::RULE_BOUNDARY_PUBLISHED_PATH_REFERENCE,
        )?
    } else {
        Vec::new()
    };
    let (boundaries, ignore_marker) = (boundary_opts.boundaries, boundary_opts.ignore_marker);

    let index_specs: Vec<urzua_core::config::IndexSpec> = config
        .enabled_rule_opts::<rules::IndexOpts>(rules::RULE_INDEX_FRESHNESS)
        .map_or_else(Vec::new, |o| o.indexes);
    let index_artifacts = read_index_artifacts(repo_root, &index_specs)?;
    let override_log = crate::discovery::read_override_log(repo_root, config)?;

    let (back_pointer_sources, decision_gate_sources, code_citation_sources) =
        read_comment_sources(session, scope, selection)?;
    notices.extend(non_text_source_notice(
        rules::RULE_CODE_DANGLING_BUG_REFERENCE,
        code_citation_sources.as_ref(),
    ));
    let document_sources = if wanted(&[rules::RULE_DOCUMENT_RESOLUTION]) {
        crate::discovery::read_document_sources(repo_root, discovered, config)?
    } else {
        None
    };
    notices.extend(unread_document_notice(repo_root, document_sources.as_ref()));
    Ok(SourceInputs {
        claims,
        trailer_claims,
        published_files,
        boundaries,
        ignore_marker,
        index_artifacts,
        override_log,
        back_pointer_sources,
        decision_gate_sources,
        code_citation_sources,
        document_sources,
    })
}

/// One warning naming the source files a rule was handed that are not valid
/// UTF-8: they are counted unreadable in its population, and a citation in one
/// is not seen, so the run says which they are rather than only how many.
fn non_text_source_notice(
    rule: &str,
    sources: Option<&rules::BackPointerSources>,
) -> Option<Notice> {
    let mut paths: Vec<String> = sources?
        .files
        .iter()
        .filter(|f| f.content.is_none())
        .map(|f| f.path.display().to_string())
        .collect();
    if paths.is_empty() {
        return None;
    }
    paths.sort();
    let shown = paths.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    let more = paths.len().saturating_sub(5);
    Some(Notice {
        severity: NoticeSeverity::Warning,
        subject: rule.to_string(),
        message: format!(
            "{} source file(s) are not valid UTF-8 and were not read, so a citation in them is not judged: {shown}{}; convert them to UTF-8 or take them out of the declared paths",
            paths.len(),
            if more > 0 { format!(" and {more} more") } else { String::new() }
        ),
        detail: None,
    })
}

/// A warning naming each declared document `document.resolution` could not
/// read as text, and why: a symlink is never followed, anything else that is
/// not UTF-8 is not text.
fn unread_document_notice(
    repo_root: &Path,
    sources: Option<&rules::BackPointerSources>,
) -> Option<Notice> {
    let mut unread: Vec<String> = sources?
        .files
        .iter()
        .filter(|f| f.content.is_none())
        .map(|f| {
            let regular = std::fs::symlink_metadata(repo_root.join(&f.path))
                .map(|m| m.is_file())
                .unwrap_or(false);
            let why = if regular {
                "not valid UTF-8"
            } else {
                "not a regular file (a symlink is not followed)"
            };
            format!("{} ({why})", f.path.display())
        })
        .collect();
    if unread.is_empty() {
        return None;
    }
    unread.sort();
    Some(Notice {
        severity: NoticeSeverity::Warning,
        subject: rules::RULE_DOCUMENT_RESOLUTION.to_string(),
        message: format!(
            "{} declared document(s) were not read, so a citation or link in them is not judged: {}; point `documents` at a regular text file",
            unread.len(),
            unread.join(", ")
        ),
        detail: None,
    })
}

/// What a path-scoped run reads source files for (`MILE-207`), or `None` for a
/// run that reads them all: a whole-corpus run, and a `--base` run, whose
/// reading scope is the corpus whatever it reports on.
fn path_scoped_read(scope: &ReportScope) -> Option<rules::ScopedRead> {
    (!scope.requested.is_empty() && scope.diff.is_none()).then(|| rules::ScopedRead {
        paths: scope.requested.clone(),
        records: scope.in_scope.clone(),
        unread: Vec::new(),
    })
}

/// The identifiers, as the record index keys them, of the records in scope.
fn scope_record_ids(
    session: &Session,
    scope: &ReportScope,
) -> HashSet<urzua_core::values::RecordId> {
    if scope.requested.is_empty() || scope.diff.is_some() {
        return HashSet::new();
    }
    let (index, _) = rules::build_index_reporting_collisions(&session.records);
    index
        .into_iter()
        .filter(|(_, record)| scope.in_scope.contains(&record.path))
        .map(|(id, _)| id)
        .collect()
}

/// The source files the three source-comment rules read, as each of them is
/// handed them. A path-scoped run reads the files under the requested paths and
/// those that cite a record in scope, not every file (`MILE-207`).
type CommentSources = (
    Option<rules::BackPointerSources>,
    Option<rules::BackPointerSources>,
    Option<rules::BackPointerSources>,
);

fn read_comment_sources(
    session: &Session,
    scope: &ReportScope,
    selection: Option<&[String]>,
) -> Result<CommentSources, String> {
    let (repo_root, config, discovered) =
        (&session.repo_root, &session.config, &session.discovered);
    let wanted = |ids: &[&str]| selection_wants(selection, ids);
    let scoped = path_scoped_read(scope);
    let ids = scope_record_ids(session, scope);
    let prefixes = rules::declared_prefixes(config);
    let vocab = rules::back_pointer_vocab(config);
    let need = |reported: bool| {
        scoped.as_ref().map(|scoped| crate::discovery::ScopeNeed {
            scoped,
            ids: &ids,
            prefixes: &prefixes,
            vocab: &vocab,
            reported,
            cited: true,
        })
    };
    // The back-pointer evidence also feeds `embodiment.consistency` and
    // `status.delivery-agreement` (`back_pointed`).
    let back_pointer_sources = if wanted(&[
        rules::RULE_EMBODIMENT_BACK_POINTER_RESOLUTION,
        rules::RULE_EMBODIMENT_CONSISTENCY,
        rules::RULE_STATUS_DELIVERY_AGREEMENT,
        rules::RULE_EVIDENCE_ACCEPTED_UNCITED,
    ]) {
        let reported = wanted(&[rules::RULE_EMBODIMENT_BACK_POINTER_RESOLUTION]);
        crate::discovery::read_back_pointer_sources(
            repo_root,
            discovered,
            config,
            need(reported).as_ref(),
        )?
    } else {
        None
    };
    let decision_gate_sources = if wanted(&[rules::RULE_EMBODIMENT_BACK_POINTER_DECISION_ACCEPTED])
    {
        crate::discovery::read_decision_gate_sources(
            repo_root,
            discovered,
            config,
            need(true).as_ref(),
        )?
    } else {
        None
    };
    let code_citation_sources = if wanted(&[rules::RULE_CODE_DANGLING_BUG_REFERENCE]) {
        crate::discovery::read_code_citation_sources(
            repo_root,
            discovered,
            config,
            scoped.as_ref(),
        )?
    } else {
        None
    };
    Ok((
        back_pointer_sources,
        decision_gate_sources,
        code_citation_sources,
    ))
}

/// Stage 2b: the index every reference resolves against, with the notices that
/// disclose what the corpus holds (`BUG-116`).
fn index_with_disclosures<'a>(
    session: &'a Session,
    notices: &mut Vec<Notice>,
) -> (rules::RecordIndex<'a>, Vec<rules::IdentifierCollision<'a>>) {
    let config = &session.config;
    // Built once and shared by every rule that resolves a reference against
    // the whole corpus (`BUG-116`).
    let (record_index, collisions) = rules::build_index_reporting_collisions(&session.records);
    notices.extend(rules::identity_collision_notices(&collisions));
    // A record satisfying a required section through an alias is disclosed
    // (`MILE-165`), only when `section.required` is on.
    if enabled_setting(config, rules::RULE_SECTION_REQUIRED).is_some() {
        notices.extend(rules::section_alias_notices(
            &session.records,
            config,
            &session.full_text,
        ));
    }

    // Every waived Done-means item is listed, by category, never omitted
    // (`ADR-96` section 3), whenever a rule that judges them is on.
    if rules::effective_level(config, rules::RULE_STATUS_WAIVED_ITEM_STALE) != RuleLevel::Off
        || rules::effective_level(config, rules::RULE_STATUS_DELIVERY_AGREEMENT) != RuleLevel::Off
    {
        notices.extend(rules::waived_item_notices(&session.records, config));
    }

    notices.extend(rules::status_children_agreement_notices(config));
    notices.extend(rules::rule_types_notices(config));

    // A declared non-reference id that now matches a real record is disclosed
    // (`ADR-75`), only when `citation.resolution` is on.
    if enabled_setting(config, rules::RULE_CITATION_RESOLUTION).is_some() {
        notices.extend(rules::non_reference_notices(
            &session.records,
            config,
            &record_index,
        ));
    }
    (record_index, collisions)
}

/// What a diff run judges a change against: the committed copies, the added and
/// changed paths, the fetched pull-request claims and the templates.
struct DiffInputs {
    /// The changed records whose gated move carries a receipt row (`ADR-102`).
    receipts: Option<HashSet<PathBuf>>,
    base_text: HashMap<PathBuf, String>,
    base_logs: Option<rules::BaseLogs>,
    base_drift: HashMap<PathBuf, HashSet<String>>,
    added_row_days: HashMap<PathBuf, rules::RowWindows>,
    added_paths: Option<Vec<PathBuf>>,
    renamed_paths: HashSet<PathBuf>,
    pull_ref_claims: rules::PullRefClaims,
    templates: urzua_core::new_record::TemplateValues,
    template_texts: HashMap<String, String>,
    changed_paths: Option<Vec<PathBuf>>,
    committed_statuses: Option<HashMap<PathBuf, rules::CommittedStatus>>,
    committed_headers: Option<rules::CommittedHeaders>,
    deleted_records: Vec<rules::DeletedRecord>,
    base_authority: urzua_core::authority::BaseAuthority,
    base_authority_rev: Option<String>,
    table_commits: TableCommits,
    path_judgements: Option<rules::PathJudgements>,
    base_record_types:
        Option<std::collections::BTreeMap<String, urzua_core::config::RecordTypeConfig>>,
    gate_config: Option<Config>,
    fail_on: urzua_core::config::FailOn,
}

/// What had drifted at the merge base in each changed record that gained a
/// drift-acknowledging `Re-verified` row, for
/// `embodiment.claim-renewal-unattested` to hold the row's named locators
/// against. Empty unless that rule is enabled on a `--base` run.
fn load_base_drift(
    session: &Session,
    changes: Option<&urzua_io::GitChanges>,
    base_text: &HashMap<PathBuf, String>,
) -> HashMap<PathBuf, HashSet<String>> {
    let mut out = HashMap::new();
    let (config, repo_root) = (&session.config, &session.repo_root);
    let Some(changes) = changes else {
        return out;
    };
    if enabled_setting(config, rules::RULE_EMBODIMENT_CLAIM_RENEWAL_UNATTESTED).is_none() {
        return out;
    }
    let cache = urzua_io::BlameCache::new(repo_root);
    let now = urzua_io::now_unix();
    for record in &session.records {
        let Some(then_text) = base_text.get(&record.path) else {
            continue;
        };
        let (id, shape) = (
            config.revision_log_id(&record.record_type),
            config.revision_log_shape(&record.record_type),
        );
        let Ok(now_text) = urzua_io::read_to_string(&repo_root.join(&record.path)) else {
            continue;
        };
        let before = urzua_core::reverify::acknowledgements(then_text, &id, &shape);
        let gained = urzua_core::reverify::acknowledgements(&now_text, &id, &shape)
            .into_iter()
            .any(|a| !before.iter().any(|b| b.row == a.row));
        if !gained {
            continue;
        }
        if let Some(drifted) = crate::discovery::compute_base_drift(
            repo_root,
            config,
            &changes.merge_base,
            &record.path,
            then_text,
            now,
            &cache,
        ) {
            out.insert(record.path.clone(), drifted);
        }
    }
    out
}

/// The window of UTC days (start, unix seconds) in which each `Re-verified`
/// row a changed record gained since the merge base may be dated, keyed by the
/// row, for `embodiment.claim-renewal-unattested` (`ADR-97` item 6): from the
/// author day of the branch's first commit to the later of the author and
/// committer day of the commit the
/// row is blamed to in the head (today for a row not yet committed). A row git
/// cannot date has no entry and is not judged on its date.
fn load_added_row_days(
    session: &Session,
    changes: Option<&urzua_io::GitChanges>,
    base_text: &HashMap<PathBuf, String>,
) -> HashMap<PathBuf, rules::RowWindows> {
    const DAY: i64 = 86_400;
    let mut out = HashMap::new();
    let (config, repo_root) = (&session.config, &session.repo_root);
    let Some(changes) = changes else {
        return out;
    };
    if enabled_setting(config, rules::RULE_EMBODIMENT_CLAIM_RENEWAL_UNATTESTED).is_none() {
        return out;
    }
    let cache = urzua_io::BlameCache::new(repo_root);
    let today = urzua_io::now_unix().div_euclid(DAY) * DAY;
    // One day of slack before the branch began: `reverify` may run just before
    // UTC midnight and the first commit be authored just after it. A branch
    // with no commit yet starts at its merge base, so a row written yesterday
    // and not yet committed passes. The merge-base fallback also fires when
    // `git log` itself errors (the window then starts at the merge base too).
    let branch_start = urzua_io::branch_first_author_unix_time(repo_root, &changes.merge_base)
        .or_else(|| urzua_io::commit_author_unix_time(repo_root, &changes.merge_base))
        .map(|t| t.div_euclid(DAY) * DAY - DAY);
    for record in &session.records {
        let Some(then_text) = base_text.get(&record.path) else {
            continue;
        };
        let (id, shape) = (
            config.revision_log_id(&record.record_type),
            config.revision_log_shape(&record.record_type),
        );
        let Ok(now_text) = urzua_io::read_to_string(&repo_root.join(&record.path)) else {
            continue;
        };
        let before = urzua_core::reverify::acknowledgements(then_text, &id, &shape);
        let mut days = HashMap::new();
        for ack in urzua_core::reverify::acknowledgements(&now_text, &id, &shape)
            .into_iter()
            .filter(|a| !before.iter().any(|b| b.row == a.row))
        {
            let Ok(Some(commit)) = cache.commit_for_line(&record.path, ack.line, None) else {
                continue;
            };
            let day = if commit.chars().all(|c| c == '0') {
                Some(today)
            } else {
                // The later of the author and committer day: an amend or a
                // fixup keeps the author time and moves the committer time.
                let (author, committer) = (
                    cache.commit_author_unix_time(&commit),
                    cache.commit_unix_time(&commit),
                );
                author
                    .into_iter()
                    .chain(committer)
                    .max()
                    .map(|t| t.div_euclid(DAY) * DAY)
            };
            if let Some(day) = day {
                days.insert(ack.row, (branch_start.map_or(day, |s| s.min(day)), day));
            }
        }
        if !days.is_empty() {
            out.insert(record.path.clone(), days);
        }
    }
    out
}

/// The types an authority status or creation gate names (the head's and the
/// base revision's), read only when `diff.decider-required` or
/// `status.decider-group-needed` will use them.
fn gated_type_names<'a>(
    rule_config: &'a Config,
    base_authority: &'a urzua_core::authority::BaseAuthority,
) -> std::collections::BTreeSet<&'a str> {
    if enabled_setting(rule_config, rules::RULE_DIFF_DECIDER_REQUIRED).is_none()
        && rule_config
            .rules
            .get(rules::RULE_STATUS_DECIDER_GROUP_NEEDED)
            .is_some_and(|s| s.level == RuleLevel::Off)
    {
        return Default::default();
    }
    let mut types = rule_config
        .authority
        .as_ref()
        .map(|a| {
            let mut t = a.gated_types();
            t.extend(a.creation_gated_types());
            t
        })
        .unwrap_or_default();
    if let Some(base) = base_authority.declared() {
        types.extend(base.gated_types());
        types.extend(base.creation_gated_types());
    }
    types
}

/// The records the diff deleted that are not a rename, for the gated types.
/// Under `base`/`both` a deleted file is a record of a gated type when the
/// base revision's declaration owns it too, so a pull request cannot exclude
/// or move the record in the change that deletes it.
fn load_deleted_records(
    session: &Session,
    changes: Option<&urzua_io::GitChanges>,
    base_authority: &urzua_core::authority::BaseAuthority,
    gated_types: &std::collections::BTreeSet<&str>,
    notices: &mut Vec<Notice>,
    warned: &mut HashSet<PathBuf>,
) -> Vec<rules::DeletedRecord> {
    let Some(c) = changes else {
        return Vec::new();
    };
    let base_types = match gate_mode(session, base_authority) {
        urzua_core::authority::DeciderTable::Base | urzua_core::authority::DeciderTable::Both
            if !gated_types.is_empty() =>
        {
            load_base_record_types(
                session,
                c,
                notices,
                (
                    rules::RULE_DIFF_DECIDER_REQUIRED,
                    "a deleted record is matched to its type by the head's declarations only",
                ),
            )
        }
        _ => None,
    };
    crate::diff_scope::deleted_gated_records(
        &session.repo_root,
        &session.config,
        base_types.as_ref(),
        &session.records,
        c,
        gated_types,
        notices,
        warned,
    )
}

fn sorted_added(changes: &urzua_io::GitChanges) -> Vec<PathBuf> {
    let mut added: Vec<PathBuf> = changes.added.iter().cloned().collect();
    added.sort();
    added
}

/// Stage 2c: read what the diff rules judge a change against.
fn read_diff_inputs(
    session: &Session,
    scope: &ReportScope,
    selection: Option<&[String]>,
    notices: &mut Vec<Notice>,
) -> Result<DiffInputs, String> {
    let (repo_root, config) = (&session.repo_root, &session.config);
    // The diff rules judge a changed record against a committed copy. A
    // proposed record is the one changed record, and its committed copy is
    // HEAD's (`MILE-191`): status transitions and version bumps are then
    // judged on a single-record edit instead of reported not-applicable.
    let head_changes = scope
        .prospective
        .as_ref()
        .map(|p| head_changes_for(repo_root, &p.path));
    let changes = scope.changed.as_ref().or(head_changes.as_ref());
    let pin_rule = rules::RULE_DIFF_PIN_CHANGED_UNATTESTED;
    let pin_level = base_rule_level(session, pin_rule, changes, notices);
    let base_text = load_base_text(session, changes, pin_level, notices)?;
    let (log_level, base_logs) = read_base_logs(session, scope, notices);
    if let Some(changed) = scope.changed.as_ref() {
        notices.extend(merge_recomputed_notice(session, changed, &base_text));
        notices.extend(pins_replaced_notice(session, changed, &base_text));
        notices.extend(replaced_directory_notices(session, changed));
    }
    let base_drift = load_base_drift(session, changes, &base_text);
    let added_row_days = load_added_row_days(session, changes, &base_text);
    let added_paths = changes.map(sorted_added);
    let pull_ref_claims = load_pull_ref_claims(session, added_paths.as_deref(), notices);
    let renamed_paths = load_renamed_paths(session, changes, notices);
    let templates = load_templates(repo_root, config, notices)?;
    let template_texts = load_template_texts(repo_root, config)?;
    // The diff rules judge the changed set itself; `None` without `--base`.
    let changed_paths = changes.map(|c| c.changed.iter().cloned().collect());
    let base_gate = load_base_gate(session, changes, (scope, selection), notices)?;
    let base_authority = base_gate.authority.clone();
    let base_authority_rev = changes
        .filter(|_| base_authority.declared().is_some())
        .map(|c| urzua_io::resolve_commit(repo_root, &c.merge_base))
        .transpose()?;
    let judged = judged_diff(scope, selection);
    let table_commits = table_commits(session, judged, base_authority_rev.as_deref());
    let base_record_types = committed_record_types(session, changes, &base_authority_rev, notices);
    let (gate_config, fail_on) =
        apply_base_gate(&session.config, &base_gate, changes.is_some(), notices);
    let gate_config = hold_level(gate_config, &session.config, pin_rule, pin_level);
    let log_rule = rules::RULE_REVISION_LOG_ROW_REMOVED;
    let gate_config = hold_level(gate_config, &session.config, log_rule, log_level);
    let rule_config = gate_config.as_ref().unwrap_or(&session.config);
    let gated_types = gated_type_names(rule_config, &base_authority);
    let path_judgements = load_path_judgements(session, judged, rule_config, &base_authority);
    // One warning per unreadable deleted base copy, whichever reader reaches it
    // first; the deletion judging goes first so the decider rule owns it.
    let mut warned = HashSet::new();
    let deleted_records = load_deleted_records(
        session,
        changes,
        &base_authority,
        &gated_types,
        notices,
        &mut warned,
    );
    let (committed_statuses, committed_headers) = changes
        .map(|c| {
            crate::diff_scope::committed_statuses(
                repo_root,
                &session.config,
                &session.records,
                c,
                &gated_types,
                notices,
                &mut warned,
            )
        })
        .map_or((None, None), |(s, h)| (Some(s), Some(h)));
    Ok(DiffInputs {
        receipts: crate::harness::receipt::for_check(session, changes),
        base_text,
        base_logs,
        base_drift,
        added_row_days,
        added_paths,
        renamed_paths,
        pull_ref_claims,
        templates,
        template_texts,
        changed_paths,
        committed_statuses,
        committed_headers,
        deleted_records,
        path_judgements,
        base_authority,
        base_authority_rev,
        table_commits,
        base_record_types,
        gate_config,
        fail_on,
    })
}

/// One warning per directory that held records at the merge base and that the
/// change makes a submodule or a symbolic link, committed, staged or, for a link,
/// only made: everything below it is then deleted, and nothing there is a record.
fn replaced_directory_notices(session: &Session, changes: &urzua_io::GitChanges) -> Vec<Notice> {
    let discovered = &session.discovered;
    let mut known: HashMap<PathBuf, Option<&str>> = HashMap::new();
    let mut made = |dir: &Path| -> Option<&'static str> {
        if discovered.submodules.contains(dir) {
            return Some("a submodule");
        }
        if discovered.index_symlinks.contains(dir) {
            return Some("a symbolic link");
        }
        *known.entry(dir.to_path_buf()).or_insert_with(|| {
            let read_through = || session.records.iter().any(|r| r.path.starts_with(dir));
            let link = crate::repo_path::is_link(&session.repo_root.join(dir));
            (link && !read_through()).then_some("a symbolic link")
        })
    };
    let mut below: std::collections::BTreeMap<PathBuf, (&str, Vec<&PathBuf>)> = Default::default();
    for path in &changes.deleted {
        let above = path.ancestors().skip(1);
        let found = above.filter_map(|dir| Some((dir, made(dir)?))).last();
        if let Some((dir, what)) = found {
            let entry = below.entry(dir.to_path_buf());
            entry.or_insert((what, Vec::new())).1.push(path);
        }
    }
    if below.is_empty() {
        return Vec::new();
    }
    let at_base = match crate::base_config::read(session, &session.config_path, changes) {
        BaseConfig::At(text) | BaseConfig::Instead { text, .. } => {
            urzua_core::config::parse(&text).ok()
        }
        _ => None,
    };
    let governed = |path: &Path| {
        let by = |config| crate::discovery::is_governed(config, path);
        by(&session.config) || at_base.as_ref().is_some_and(by)
    };
    below
        .into_iter()
        .map(|(dir, (what, held))| (dir, what, held.iter().filter(|p| governed(p)).count()))
        .filter(|(_, _, records)| *records > 0)
        .map(|(dir, what, records)| Notice {
            severity: NoticeSeverity::Warning,
            subject: crate::NOTICE_DIRECTORY_REPLACED.to_string(),
            message: format!(
                "{} held {records} record(s) at the merge base, and the change makes it {what}. No record below one is examined, and a record the change did not move elsewhere counts as deleted. If that is not meant, make it a directory again",
                dir.display()
            ),
            detail: None,
        })
        .collect()
}

/// The full ids of the commits that hold the head's and the base's `authority`
/// tables; `None` for a table no commit is known to hold.
#[derive(Default)]
struct TableCommits {
    head: Option<String>,
    base: Option<String>,
}

fn table_commits(
    session: &Session,
    changes: Option<&urzua_io::GitChanges>,
    base_authority_rev: Option<&str>,
) -> TableCommits {
    let Some(changes) = changes else {
        return TableCommits::default();
    };
    let committed_at_base =
        || match crate::base_config::read(session, &session.config_path, changes) {
            BaseConfig::At(_) => true,
            BaseConfig::Instead { committed, .. } => committed,
            _ => false,
        };
    TableCommits {
        head: urzua_io::resolve_commit(&session.repo_root, "HEAD")
            .ok()
            .filter(|head| crate::base_config::holds_the_table(session, head)),
        base: base_authority_rev
            .filter(|_| committed_at_base())
            .map(str::to_string),
    }
}

/// The base revision's protected-paths judge's answer for each changed path a
/// path gate covers (`MILE-439`, the maintainer's decision 4297): the judge the
/// merge base's configuration declares, never the head's, so a pull request
/// cannot bring its own. It is told the base copy as `before` and the checkout's
/// as `after`, with `tool` and `actor` `ci`, and runs in a checkout of the merge
/// base, so its script is the base's. Only an `allow` lifts the decider
/// requirement; the rule reports every answer. Not put to the judge: a change to
/// the configuration file's `harness` or `authority` block, a path whose path
/// gates name different decider groups, and a copy reached through a symbolic
/// link or not valid UTF-8. `None` with no `--base`, with the rule off or not
/// selected, or with no judge at the base.
fn load_path_judgements(
    session: &Session,
    changes: Option<&urzua_io::GitChanges>,
    rule_config: &Config,
    base_authority: &urzua_core::authority::BaseAuthority,
) -> Option<rules::PathJudgements> {
    let changes = changes?;
    enabled_setting(rule_config, rules::RULE_DIFF_DECIDER_REQUIRED)?;
    let head_table = rule_config.authority.as_ref()?;
    let (config_names, base) = base_judge_config(session, changes)?;
    let decl = base.harness.as_ref()?.protected_judge()?.clone();
    let tables = rules::tables_in_force(head_table, base_authority);
    let mut changed: Vec<&PathBuf> = changes.changed.iter().collect();
    changed.sort();
    changed.dedup();
    let mut out = rules::PathJudgements::new();
    let mut checkout: Option<Result<urzua_io::CommitCheckout, String>> = None;
    for rel in changed {
        let gates: Vec<(&urzua_core::authority::Gate, &str)> = tables
            .iter()
            .flat_map(|t| t.gates.iter().filter(|g| g.is_path_gate()))
            .filter_map(|g| {
                g.paths
                    .iter()
                    .find(|e| urzua_core::rules::path_matches_entry(rel, e))
                    .map(|e| (g, e.as_str()))
            })
            .collect();
        if gates.is_empty() {
            continue;
        }
        let ctx = PathJudging {
            root: &session.repo_root,
            changes,
            config_names: &config_names,
            base: &base,
            decl: &decl,
        };
        out.insert(
            rel.clone(),
            judge_changed_path(&ctx, rel, &gates, &mut checkout),
        );
    }
    Some(out)
}

/// The changes a run puts to the protected-paths judge: a real `--base` diff,
/// when the selection runs the decider rule.
fn judged_diff<'a>(
    scope: &'a ReportScope,
    selection: Option<&[String]>,
) -> Option<&'a urzua_io::GitChanges> {
    scope
        .changed
        .as_ref()
        .filter(|_| selection_wants(selection, &[rules::RULE_DIFF_DECIDER_REQUIRED]))
}

/// The configuration file's repository paths and the base revision's
/// configuration. A configuration outside the repository is a trusted copy of
/// the base revision's (the base authority job passes one): it is the base's,
/// and the file it was copied from is the default configuration path.
fn base_judge_config(
    session: &Session,
    changes: &urzua_io::GitChanges,
) -> Option<(Vec<PathBuf>, Config)> {
    let root = &session.repo_root;
    let default = crate::discovery::default_config_path(root);
    let names = |file: &Path| crate::repo_path::config_names(root, file);
    match crate::base_config::read(session, &session.config_path, changes) {
        BaseConfig::At(text) => Some((
            names(&session.config_path),
            urzua_core::config::parse(&text).ok()?,
        )),
        BaseConfig::Instead { text, .. } => {
            let mut both = names(&session.config_path);
            both.extend(names(&default));
            Some((both, urzua_core::config::parse(&text).ok()?))
        }
        BaseConfig::Outside => Some((names(&default), session.config.clone())),
        BaseConfig::Absent
        | BaseConfig::Unchanged
        | BaseConfig::LedOut(_)
        | BaseConfig::Unreadable(_) => None,
    }
}

struct PathJudging<'a> {
    root: &'a Path,
    changes: &'a urzua_io::GitChanges,
    config_names: &'a [PathBuf],
    base: &'a Config,
    decl: &'a urzua_core::harness::JudgeDecl,
}

/// The base revision's judge's answer for one changed path the path gates
/// `gates` cover, run in `checkout` (made on first use).
fn judge_changed_path(
    ctx: &PathJudging<'_>,
    rel: &PathBuf,
    gates: &[(&urzua_core::authority::Gate, &str)],
    checkout: &mut Option<Result<urzua_io::CommitCheckout, String>>,
) -> rules::PathJudgement {
    use crate::harness::protected_judge;
    let (root, shown) = (ctx.root, rel.display());
    let (gate, entry) = gates[0];
    let still = |line: String| rules::PathJudgement {
        allowed: false,
        line: format!("{shown}: {line}; a decider is still required"),
    };
    let not_asked = |why: String| {
        still(format!(
            "the base revision's protected-paths judge was not asked, because {why}"
        ))
    };
    if gates.iter().any(|(g, _)| g.by != gate.by) {
        return not_asked("more than one decider group's path gate covers it".into());
    }
    let before = match urzua_io::read_at_commit_if_present(root, &ctx.changes.merge_base, rel) {
        Ok(text) => text,
        Err(e) => return not_asked(format!("the merge base's copy could not be read ({e})")),
    };
    let after = match protected_judge::read_text(root, rel) {
        Ok(text) => text,
        Err(why) => return not_asked(format!("the checkout's copy cannot be judged: {why}")),
    };
    if ctx.config_names.contains(rel)
        && protected_judge::config_blocks_differ(before.as_deref(), after.as_deref())
    {
        return still("the base revision's protected-paths judge is not asked about a change to the configuration's harness or authority block".into());
    }
    let dir = checkout
        .get_or_insert_with(|| protected_judge::committed_dir(root, &ctx.changes.merge_base));
    let dir = match dir {
        Ok(dir) => dir,
        Err(why) => return still(answer_line(&protected_judge::failed(ctx.decl, why.clone()))),
    };
    if let Err(why) = protected_judge::read_text(dir.path(), rel) {
        return not_asked(format!("the merge base's copy cannot be judged: {why}"));
    }
    let place = protected_judge::Place {
        root,
        judge_dir: dir.path(),
        plan_root: dir.path(),
        plan_config: ctx.base,
    };
    let subject = protected_judge::Subject {
        rel,
        tool: "ci",
        actor: "ci",
        entry,
        by: &gate.by,
        before: before.as_deref(),
        after: after.as_deref(),
    };
    match protected_judge::ask(&place, ctx.decl, &subject) {
        protected_judge::Answer::Allow(reason) => rules::PathJudgement {
            allowed: true,
            line: format!("{shown}: allowed by the base revision's protected-paths judge: {reason}; no decider is required for the path"),
        },
        other => still(answer_line(&other)),
    }
}

/// How a judgement that keeps the decider reads.
fn answer_line(answer: &crate::harness::protected_judge::Answer) -> String {
    use crate::harness::protected_judge::Answer;
    match answer {
        Answer::Allow(reason) => {
            format!("the base revision's protected-paths judge allowed it: {reason}")
        }
        Answer::Escalate(reason) => {
            format!("the base revision's protected-paths judge escalated it: {reason}")
        }
        Answer::Refuse(reason) => {
            format!("the base revision's protected-paths judge refused it: {reason}")
        }
    }
}

/// Applies `authority.waivable` (`ADR-89` amendment of 2026-11-09, gate
/// waivers) to the waivers of `diff.decider-required`: under `never` none
/// counts, under `base` only one the diff leaves untouched (so the base revision
/// holds it as it is) counts, and a run with no diff cannot tell, so none does.
/// A waiver of any other rule is untouched. Each ignored waiver is named in an
/// info notice, so it is never silently dropped.
///
/// This relies on `Suppression.id` being the waiver's repo-relative path: the
/// diff's changed-path set is matched against it to tell a touched waiver from
/// an untouched one.
fn restrict_decider_waivers(
    waivers: Vec<urzua_core::waiver::Suppression>,
    waivable: urzua_core::authority::Waivable,
    changed: Option<&[PathBuf]>,
    notices: &mut Vec<Notice>,
) -> Vec<urzua_core::waiver::Suppression> {
    use urzua_core::authority::Waivable;
    let rule = rules::RULE_DIFF_DECIDER_REQUIRED;
    if waivable == Waivable::Any {
        return waivers;
    }
    let mut ignored: Vec<String> = Vec::new();
    let kept = waivers
        .into_iter()
        .filter(|w| {
            if w.rule != rule {
                return true;
            }
            let held_by_base = waivable == Waivable::Base
                && changed.is_some_and(|c| !c.iter().any(|p| p == std::path::Path::new(&w.id)));
            if !held_by_base {
                ignored.push(w.id.clone());
            }
            held_by_base
        })
        .collect();
    if !ignored.is_empty() {
        ignored.sort();
        notices.push(Notice {
            severity: NoticeSeverity::Info,
            subject: rule.to_string(),
            message: format!(
                "authority.waivable is '{}': {} ignored for {rule}, so a gated change is cleared by a decider, not a record ({}): {}",
                waivable.as_str(),
                if ignored.len() == 1 { "a waiver is" } else { "waivers are" },
                if waivable == Waivable::Never {
                    "no waiver of this rule counts"
                } else {
                    "only a waiver the base revision holds unchanged counts"
                },
                ignored.join(", ")
            ),
            detail: None,
        });
    }
    kept
}

/// Whether the run judges a real `--base` diff with a rule that reads the base
/// revision's decider table.
fn judges_by_the_base(scope: &ReportScope, selection: Option<&[String]>) -> bool {
    let readers = [
        rules::RULE_DIFF_DECIDER_REQUIRED,
        rules::RULE_STATUS_DECIDER_GROUP_NEEDED,
    ];
    scope.changed.is_some() && selection_wants(selection, &readers)
}

/// What the base revision's config says about the decider gate
/// (`authority.decider_table`, `ADR-89` amendment of 2026-11-09): its
/// `authority` table, its `diff.decider-required` setting and its `fail_on`,
/// all from the same config text. Read on every run with a diff, whatever the
/// head declares, because a pull request can drop the head's `authority`, turn
/// the rule off or lower `fail_on`. A config the base does not have is
/// `Absent`. One that exists and cannot be read refuses a run that judges by it
/// (BUG-312), whatever the head declares: only the base could say that nothing
/// is gated. One that can be read and does not load refuses where either side
/// names an `authority`. One found in place of the caller's is judged beside the
/// head's table, never instead of it.
fn load_base_gate(
    session: &Session,
    changes: Option<&urzua_io::GitChanges>,
    (scope, selection): (&ReportScope, Option<&[String]>),
    notices: &mut Vec<Notice>,
) -> Result<urzua_core::authority::BaseGate, String> {
    use urzua_core::authority::{declares_authority, BaseAuthority, BaseGate, DeciderTable};
    let rule = rules::RULE_DIFF_DECIDER_REQUIRED;
    let Some(changes) = changes else {
        return Ok(BaseGate::absent());
    };
    let head = session.config.authority.as_ref();
    let head_declares = head.is_some() || enabled_setting(&session.config, rule).is_some();
    let mut without_table = |authority: BaseAuthority, message: String| {
        if head_declares {
            notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: rule.to_string(),
                message,
                detail: None,
            });
        }
        BaseGate {
            authority,
            ..BaseGate::absent()
        }
    };
    let head_wants = head.is_some_and(|a| a.needs_base());
    let does_not_load = |why| Refusal { why, fix: REPAIR };
    let (Refusal { why, fix }, wanted) =
        match crate::base_config::read(session, &session.config_path, changes)
        {
            BaseConfig::Absent => return BaseGate::from_config_text(None, rule),
            BaseConfig::Outside => {
                return Ok(without_table(
                    BaseAuthority::Outside,
                    format!(
                        "the configuration {} is outside the repository and no link in the repository leads to it, so it is taken as the caller's copy and not the change's own file: a gated change is judged by the table in it, the head table of this run, and no base revision is read. Whoever passed --config vouches that it is the base branch's",
                        session.config_path.display()
                    ),
                ))
            }
            BaseConfig::Unchanged => {
                return Ok(without_table(
                    BaseAuthority::Outside,
                    format!(
                        "the configuration {} leads to a file outside this repository's tracked files, and the change leaves every link and submodule on the way as the base revision has it, so the file is not the change's own: a gated change is judged by the table in it, the head table of this run. Whoever keeps that file vouches for it",
                        session.config_path.display()
                    ),
                ))
            }
            BaseConfig::LedOut(refusal) => (refusal, head_wants),
            BaseConfig::Unreadable(refusal) => (refusal, true),
            BaseConfig::At(text) => match BaseGate::from_config_text(Some(&text), rule) {
                Ok(gate) => return Ok(gate),
                Err(why) => (does_not_load(why), head_wants || declares_authority(&text)),
            },
            BaseConfig::Instead { text, .. } => match BaseGate::from_config_text(Some(&text), rule) {
                Ok(mut gate) => {
                    if let BaseAuthority::Declared(table) = &mut gate.authority {
                        table.decider_table = Some(DeciderTable::Both);
                    }
                    return Ok(gate);
                }
                Err(why) => (does_not_load(why), head_wants || declares_authority(&text)),
            },
        };
    if wanted && judges_by_the_base(scope, selection) {
        return Err(format!(
            "the configuration a change is judged by is read from the base revision, and it cannot be: {why}. The change's own configuration is not used in its place, so nothing was judged. {fix}"
        ));
    }
    Ok(without_table(
        BaseAuthority::Unreadable,
        format!("{why}, so authority.decider_table cannot read the base table and the head table is used"),
    ))
}

/// The mode in force: the stricter of the head's `authority.decider_table`
/// and the base revision's.
fn gate_mode(
    session: &Session,
    base: &urzua_core::authority::BaseAuthority,
) -> urzua_core::authority::DeciderTable {
    urzua_core::authority::effective_mode(session.config.authority.as_ref(), base)
}

/// The base revision's `record_types`, read from its whole config. A config the
/// base lacks gives none; one that does not load is said in a warning notice
/// and the head's declarations alone are used.
fn load_base_record_types(
    session: &Session,
    changes: &urzua_io::GitChanges,
    notices: &mut Vec<Notice>,
    (subject, consequence): (&str, &str),
) -> Option<std::collections::BTreeMap<String, urzua_core::config::RecordTypeConfig>> {
    let base = crate::base_config::read(session, &session.config_path, changes);
    let (BaseConfig::At(text) | BaseConfig::Instead { text, .. }) = base else {
        return None;
    };
    match urzua_core::config::parse(&text) {
        Ok(base) => Some(base.record_types),
        Err(e) => {
            notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: subject.to_string(),
                message: format!(
                    "the base revision's config does not load ({e}), so {consequence}"
                ),
                detail: None,
            });
            None
        }
    }
}

/// The record types of the config the committed `authority` table came from,
/// so `status.decider-group-needed` reads a record's type and status field
/// from the same revision as the gates.
fn committed_record_types(
    session: &Session,
    changes: Option<&urzua_io::GitChanges>,
    rev: &Option<String>,
    notices: &mut Vec<Notice>,
) -> Option<std::collections::BTreeMap<String, urzua_core::config::RecordTypeConfig>> {
    let c = changes.filter(|_| rev.is_some())?;
    load_base_record_types(
        session,
        c,
        notices,
        (
            rules::RULE_STATUS_DECIDER_GROUP_NEEDED,
            "a record's type and status field are read from the head's declarations",
        ),
    )
}

/// The notices the decider gate owes a run: the missing-actors one and the
/// "no --base" decider-table one.
fn decider_gate_notices(
    config: &Config,
    context: &Context<'_>,
    (has_base, has_actors): (bool, bool),
    selection: Option<&[String]>,
) -> Vec<Notice> {
    let mut out = actors_notices(
        context.gate_config.as_ref().unwrap_or(config),
        has_actors,
        has_base,
        selection,
    );
    out.extend(decider_table_notices(
        config, has_base, has_actors, selection,
    ));
    out
}

/// Whether a `diff.decider-required` setting asks for evidence.
fn evidence_of(setting: &urzua_core::config::RuleSetting) -> urzua_core::config::RequireEvidence {
    use urzua_core::config::RuleOpts;
    urzua_core::rules::DeciderRequiredOpts::from_setting(setting).require_evidence
}

/// The stricter of the head's and the base's `diff.decider-required` setting,
/// level and option by option: the higher level (with the setting that holds it),
/// and the stricter `require_evidence` of the two, the rule's only option.
fn stricter_decider_setting(
    head: Option<&urzua_core::config::RuleSetting>,
    base: &urzua_core::config::RuleSetting,
) -> urzua_core::config::RuleSetting {
    let head_level = head.map_or(RuleLevel::Off, |s| s.level);
    let mut merged = if base.level > head_level {
        base.clone()
    } else {
        head.cloned().unwrap_or_default()
    };
    let strictest = head
        .map_or(urzua_core::config::RequireEvidence::Never, evidence_of)
        .max(evidence_of(base));
    if strictest != urzua_core::config::RequireEvidence::Never {
        merged.require_evidence = Some(strictest);
    }
    merged
}

/// The waivers in force: the records' waivers, less those `authority.waivable`
/// ignores for `diff.decider-required`.
fn effective_waivers(
    session: &Session,
    context: &Context<'_>,
    notices: &mut Vec<Notice>,
) -> Vec<urzua_core::waiver::Suppression> {
    let loaded = load_waivers(session, notices);
    let waivable = urzua_core::authority::effective_waivable(
        session.config.authority.as_ref(),
        &context.base_authority,
    );
    restrict_decider_waivers(loaded, waivable, context.changed_paths.as_deref(), notices)
}

/// Applies the base revision's decider-gate settings under
/// `authority.decider_table: base` or `both` (the mode in force is the
/// stricter of the head's and the base's): the rule's level and options and
/// `fail_on` are the stricter of the base's and the head's, and an `authority`
/// the head dropped is replaced by an empty one so the base table is still
/// judged. Returns the config to run with (`None`: the head's own) and the
/// exit threshold. A base with no `authority` cannot be judged against, so the
/// head table is, and a notice says so.
fn apply_base_gate(
    config: &Config,
    base: &urzua_core::authority::BaseGate,
    has_base: bool,
    notices: &mut Vec<Notice>,
) -> (Option<Config>, urzua_core::config::FailOn) {
    use urzua_core::authority::{effective_mode, AuthorityDecl, DeciderTable};
    let rule = rules::RULE_DIFF_DECIDER_REQUIRED.to_string();
    let mode = effective_mode(config.authority.as_ref(), &base.authority);
    if !has_base || mode == DeciderTable::Head {
        return (None, config.fail_on);
    }
    let note = |message: String| Notice {
        severity: NoticeSeverity::Info,
        subject: rule.clone(),
        message,
        detail: None,
    };
    if base.authority.is_absent() {
        notices.push(note(format!(
            "authority.decider_table is '{}' but the base revision has no config file or no authority section, so it names no decider and no gate: the head table is judged instead",
            mode.as_str()
        )));
    }
    let mut adjusted = config.clone();
    let mut changed = false;
    if adjusted.authority.is_none() {
        adjusted.authority = Some(AuthorityDecl::none());
        changed = true;
        notices.push(note(
            "the head dropped the authority section; the base revision's is still judged"
                .to_string(),
        ));
    }
    let head_setting = config.rules.get(&rule);
    let head_level = head_setting.map_or(RuleLevel::Off, |s| s.level);
    if let Some(base_rule) = base.rule.as_ref() {
        let merged = stricter_decider_setting(head_setting, base_rule);
        let base_evidence_stricter = evidence_of(base_rule)
            > head_setting.map_or(urzua_core::config::RequireEvidence::Never, evidence_of);
        if head_setting != Some(&merged) {
            adjusted.rules.insert(rule.clone(), merged);
            changed = true;
            if base_rule.level > head_level {
                notices.push(note(format!(
                    "{rule} is '{}' at the base revision and '{}' here: the base's stricter setting applies",
                    base_rule.level.as_str(),
                    head_level.as_str()
                )));
            }
            if base_evidence_stricter {
                notices.push(note(format!(
                    "{rule} sets a stricter require_evidence at the base revision than here: the base's stricter option applies"
                )));
            }
        }
    }
    let fail_on = config.fail_on.max(base.fail_on.unwrap_or_default());
    if fail_on != config.fail_on {
        notices.push(note(
            "fail_on is 'warning' at the base revision and 'error' here: the base's stricter threshold applies".to_string(),
        ));
    }
    (changed.then_some(adjusted), fail_on)
}

/// `authority.decider_table: base` or `both` names a base revision, and a run
/// with no `--base` has none: the head table is what is read (the harness
/// guardrails always read it), and the report says so.
fn decider_table_notices(
    config: &Config,
    has_base: bool,
    has_actors: bool,
    selection: Option<&[String]>,
) -> Vec<Notice> {
    use urzua_core::authority::DeciderTable;
    let rule = rules::RULE_DIFF_DECIDER_REQUIRED;
    let mode = config.authority.as_ref().and_then(|a| a.decider_table);
    // Said only when `--actors` names who made a change there is no base to
    // judge: a plain local check has nothing for the rule to judge.
    if has_base
        || !has_actors
        || !matches!(mode, Some(DeciderTable::Base | DeciderTable::Both))
        || enabled_setting(config, rule).is_none()
        || selection.is_some_and(|s| !s.iter().any(|r| r == rule))
    {
        return Vec::new();
    }
    vec![Notice {
        severity: NoticeSeverity::Info,
        subject: rule.to_string(),
        message: format!(
            "authority.decider_table is '{}' but this run has no --base, so there is no base revision to read: the head table is used",
            mode.map_or("head", DeciderTable::as_str)
        ),
        detail: None,
    }]
}

/// Stage 2: read everything the rules are handed.
fn load_context<'a>(
    session: &'a Session,
    scope: &ReportScope,
    selection: Option<&[String]>,
) -> Result<(Context<'a>, Vec<Notice>), String> {
    let (repo_root, config, discovered) =
        (&session.repo_root, &session.config, &session.discovered);
    let mut notices: Vec<Notice> = Vec::new();
    let sources = read_source_inputs(session, scope, selection, &mut notices)?;
    // One blame per file for the whole run, shared by drift, claim ages and
    // claim measures.
    let blame = urzua_io::BlameCache::new(repo_root);

    // Drift is read only by `embodiment.consistency`, so a selection that leaves
    // it out skips the git history it would cost.
    let drift_wanted =
        selection.is_none_or(|s| s.iter().any(|r| r == rules::RULE_EMBODIMENT_CONSISTENCY));
    let (drift, claim_ages) = if drift_wanted {
        load_drift(session, scope, &blame)
    } else {
        (Default::default(), HashMap::new())
    };
    discovery_notices(discovered, &drift, &mut notices);

    let claim_wanted = selection_wants(selection, &[rules::RULE_EMBODIMENT_CLAIM_EXPIRED])
        && enabled_setting(config, rules::RULE_EMBODIMENT_CLAIM_EXPIRED).is_some();
    let (claim_line_times, claim_seeds) = if claim_wanted {
        load_claim_measures(session, scope, &blame, &mut notices)
    } else {
        (HashMap::new(), HashMap::new())
    };

    let (record_index, collisions) = index_with_disclosures(session, &mut notices);
    let back_pointed = cited_records(sources.back_pointer_sources.as_ref(), config, &record_index);
    let refs_snapshot = load_refs_with_notice(config, repo_root, selection, &mut notices);
    let diff = read_diff_inputs(session, scope, selection, &mut notices)?;

    Ok((
        Context {
            session,
            claims: sources.claims,
            trailer_claims: sources.trailer_claims,
            published_files: sources.published_files,
            boundaries: sources.boundaries,
            ignore_marker: sources.ignore_marker,
            index_artifacts: sources.index_artifacts,
            override_log: sources.override_log,
            back_pointer_sources: sources.back_pointer_sources,
            decision_gate_sources: sources.decision_gate_sources,
            code_citation_sources: sources.code_citation_sources,
            document_sources: sources.document_sources,
            back_pointed,
            drift,
            claim_ages,
            claim_line_times,
            claim_seeds,
            stale_pins: load_stale_pins(session, selection),
            now_unix: urzua_io::now_unix(),
            refs_snapshot,
            record_index,
            collisions,
            untracked_records: crate::discovery::untracked_records(
                repo_root,
                config,
                &discovered.paths,
            ),
            live_paths: live_paths(discovered),
            changed_paths: diff.changed_paths,
            added_paths: diff.added_paths,
            renamed_paths: diff.renamed_paths,
            pull_ref_claims: diff.pull_ref_claims,
            committed_statuses: diff.committed_statuses,
            committed_headers: diff.committed_headers,
            deleted_records: diff.deleted_records,
            actors: None,
            session_receipts: diff.receipts,
            actors_expected: false,
            base_authority: diff.base_authority,
            base_authority_rev: diff.base_authority_rev,
            table_commits: diff.table_commits,
            path_judgements: diff.path_judgements,
            base_record_types: diff.base_record_types,
            gate_config: diff.gate_config,
            fail_on: diff.fail_on,
            repo_root: repo_root.clone(),
            base_text: diff.base_text,
            base_logs: diff.base_logs,
            base_drift: diff.base_drift,
            added_row_days: diff.added_row_days,
            templates: diff.templates,
            template_texts: diff.template_texts,
            record_only: scope.prospective.is_some(),
            selected: selection.map(|s| s.iter().cloned().collect()),
            tree: rules::WORKING_TREE.to_string(),
        },
        notices,
    ))
}

fn discovery_notices(
    discovered: &urzua_io::DiscoveredFiles,
    drift: &crate::discovery::DriftedRecords,
    notices: &mut Vec<Notice>,
) {
    notices.extend(crate::discovery::missing_record_notices(
        &discovered.unstaged_deletions,
    ));
    notices.extend(crate::discovery::drift_notices(
        drift.shallow,
        &drift.git_problems,
    ));
}

/// The discovered paths that are not staged for deletion.
fn live_paths(discovered: &urzua_io::DiscoveredFiles) -> Vec<PathBuf> {
    discovered
        .paths
        .iter()
        .filter(|p| !discovered.staged_deletions.contains(*p))
        .cloned()
        .collect()
}

/// The added records that are a rename, not a creation (`header.scaffold-mismatch`,
/// `MILE-103`): a record added at a new path whose `Stable-Id` a record deleted
/// by the same diff carried at the merge base. Read only while the rule is
/// enabled; a deleted copy that cannot be read is disclosed and its record then
/// judged as a creation, the stricter reading.
fn load_renamed_paths(
    session: &Session,
    changes: Option<&urzua_io::GitChanges>,
    notices: &mut Vec<Notice>,
) -> HashSet<PathBuf> {
    let (Some(changes), Some(_)) = (
        changes,
        enabled_setting(&session.config, rules::RULE_HEADER_SCAFFOLD_MISMATCH),
    ) else {
        return HashSet::new();
    };
    let mut deleted: Vec<&PathBuf> = changes
        .deleted
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")))
        .collect();
    deleted.sort();
    let mut gone: HashSet<String> = HashSet::new();
    for path in deleted {
        match urzua_io::read_at_commit(&session.repo_root, &changes.merge_base, path) {
            Ok(text) => {
                let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                let record_type = session
                    .config
                    .sorted_type_names()
                    .into_iter()
                    .find(|t| {
                        let c = &session.config.record_types[*t];
                        match c.folder_entry() {
                            Some(_) => c.governs_path(path),
                            None => c.owns_dir(path.parent()) && !c.excludes(file_name),
                        }
                    })
                    .map_or("", String::as_str);
                let record =
                    urzua_core::record::Record::parse_declared(&session.config, path.clone(), record_type, &text);
                if let Some(id) = record.header.get_reserved("Stable-Id") {
                    if !id.trim().is_empty() {
                        gone.insert(id.trim().to_string());
                    }
                }
            }
            Err(e) => notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: rules::RULE_HEADER_SCAFFOLD_MISMATCH.to_string(),
                message: format!(
                    "could not read {} at the merge base ({e}), so a record renamed from it is judged as a new one",
                    path.display()
                ),
                detail: None,
            }),
        }
    }
    session
        .records
        .iter()
        .filter(|r| changes.added.contains(&r.path))
        .filter(|r| {
            r.header
                .get_reserved("Stable-Id")
                .is_some_and(|id| gone.contains(id.trim()))
        })
        .map(|r| r.path.clone())
        .collect()
}

/// Reads every pinned locator of every record and keeps the records whose pin
/// no longer matches (`embodiment.pin-stale`, `fix --rebaseline`'s own
/// detection). Nothing is read when the rule is off or a `--rules` selection
/// leaves it out.
fn load_stale_pins(session: &Session, selection: Option<&[String]>) -> rules::StalePinScan {
    let id = rules::RULE_EMBODIMENT_PIN_STALE;
    if rules::effective_level(&session.config, id) == RuleLevel::Off
        || !selection_wants(selection, &[id])
    {
        return rules::StalePinScan::default();
    }
    let texts = crate::file_texts::FileTexts::new(session.repo_root.clone(), &session.config);
    let read = |locator: &urzua_core::locator::Locator| {
        crate::pins::read_pin(&session.repo_root, &session.config, &texts, locator)
    };
    let detect =
        || urzua_core::fix::detect_rebaselines_examined(&session.records, &session.config, &read);
    // The scan runs before the rule does, so the rule's `types:` is applied
    // here: its population and examined set must agree with what it reports.
    let (population, found, _failed_pins, examined) =
        match rules::records_outside_types(&session.config, id, &session.records) {
            Some(excluded) => urzua_core::report::with_records_outside_types(excluded, detect),
            None => detect(),
        };
    rules::StalePinScan {
        population: Some(population),
        found,
        examined,
    }
}

/// The refs `identity.open-pr-collision` compares against (`ADR-93` clause 7): read
/// only when the rule is enabled and the run has a diff, from what is already in
/// `refs/urzua/pr`. `check` never fetches (clause 8); with no refs the rule's
/// notice says how to fetch them, so a run over nothing is not read as clean.
fn load_pull_ref_claims(
    session: &Session,
    added: Option<&[PathBuf]>,
    notices: &mut Vec<Notice>,
) -> rules::PullRefClaims {
    let (Some(added), Some(_)) = (
        added,
        enabled_setting(&session.config, rules::RULE_IDENTITY_OPEN_PR_COLLISION),
    ) else {
        return Default::default();
    };
    let added: HashSet<&PathBuf> = added.iter().collect();
    let ids: HashSet<urzua_core::values::RecordId> = session
        .records
        .iter()
        .filter(|r| added.contains(&r.path))
        .filter_map(rules::record_id)
        .map(|id| urzua_core::values::RecordId::new(&id))
        .collect();
    match crate::discovery::read_pull_ref_claims(&session.repo_root, &session.config, &ids) {
        Ok(claims) => {
            if claims.refs.is_empty() {
                let pattern = session
                    .config
                    .new
                    .pull_ref_patterns
                    .first()
                    .map_or("refs/pull/*/head", String::as_str);
                notices.push(rules::open_pr_missing_refs_notice(
                    &session.config.new.remote,
                    pattern,
                ));
            }
            claims
        }
        Err(e) => {
            notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: rules::RULE_IDENTITY_OPEN_PR_COLLISION.to_string(),
                message: format!(
                    "could not read the fetched pull request refs ({e}), so the rule compared against nothing"
                ),
                detail: None,
            });
            Default::default()
        }
    }
}

/// Reads the actors file the gate action writes (`MILE-200`): JSON,
/// `{"schema": 1, "pr_author": LOGIN, "approvers": [LOGIN, ...]}`. A file that
/// cannot be read, is not JSON or does not have that shape is a could-not-run:
/// a run told who made a change and unable to read it must not pass as if it
/// had not been told.
fn read_actors(path: &Path) -> Result<urzua_core::authority::Actors, Failure> {
    let said = |why: String| -> Failure {
        Failure::environment(format!("urzua check --actors {}: {why}", path.display()))
    };
    let text =
        std::fs::read_to_string(path).map_err(|e| said(format!("could not be read: {e}")))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| said(format!("is not valid JSON: {e}")))?;
    if value.get("schema").and_then(|s| s.as_u64()) != Some(1) {
        return Err(said("must carry \"schema\": 1".to_string()));
    }
    let pr_author = match value.get("pr_author") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Some(_) => return Err(said("pr_author must be a login string or null".to_string())),
    };
    let approvers = match value.get("approvers") {
        None | Some(serde_json::Value::Null) => Vec::new(),
        Some(serde_json::Value::Array(list)) => list
            .iter()
            .map(|v| match v.as_str().map(str::trim) {
                Some(s) if !s.is_empty() => Ok(s.to_string()),
                _ => Err(said(
                    "approvers must be a list of login strings".to_string(),
                )),
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => {
            return Err(said(
                "approvers must be a list of login strings".to_string(),
            ))
        }
    };
    Ok(urzua_core::authority::Actors {
        pr_author,
        approvers,
    })
}

/// An actors file nothing reads is said, never ignored (`MILE-200`): the rule is
/// off, or the run has no `--base` for it to judge.
fn actors_notices(
    config: &Config,
    given: bool,
    has_base: bool,
    selection: Option<&[String]>,
) -> Vec<Notice> {
    if !given {
        return Vec::new();
    }
    let rule = rules::RULE_DIFF_DECIDER_REQUIRED;
    let why = if enabled_setting(config, rule).is_none() {
        format!("{rule} is not enabled in the configuration")
    } else if selection.is_some_and(|s| !s.iter().any(|r| r == rule)) {
        format!("--rules leaves {rule} out")
    } else if !has_base {
        format!("{rule} judges a --base diff and this run has no --base")
    } else {
        return Vec::new();
    };
    vec![Notice {
        severity: NoticeSeverity::Warning,
        subject: rule.to_string(),
        message: format!("the --actors file was read by no rule: {why}"),
        detail: None,
    }]
}

/// Records a source comment cites (`MILE-128`).
fn cited_records(
    sources: Option<&rules::BackPointerSources>,
    config: &Config,
    index: &rules::RecordIndex,
) -> rules::BackPointerEvidence {
    sources
        .map(|s| {
            rules::back_pointer_evidence(
                &s.files,
                &s.back_pointer_paths,
                &s.test_paths,
                config,
                index,
            )
        })
        .unwrap_or_default()
}

/// The committed snapshot of issue and pull request numbers (`MILE-143`): a
/// file read, never a request, so `check` stays offline.
fn load_refs_with_notice(
    config: &Config,
    repo_root: &Path,
    selection: Option<&[String]>,
    notices: &mut Vec<Notice>,
) -> Result<RefsSnapshot, String> {
    let refs_snapshot = load_refs_snapshot(config, repo_root);
    // Said only when the rule that reads the snapshot is part of the run.
    let wanted = selection_wants(selection, &[rules::RULE_CITATION_ISSUE_EXISTS]);
    if let (true, Some(refs), Ok(snapshot)) =
        (wanted, issue_refs_declaration(config), &refs_snapshot)
    {
        notices.push(refs_notice(&refs.snapshot, snapshot));
    }
    refs_snapshot
}

fn refs_notice(snapshot_path: &str, snapshot: &RefsSnapshot) -> Notice {
    Notice {
        severity: NoticeSeverity::Info,
        subject: rules::RULE_CITATION_ISSUE_EXISTS.to_string(),
        message: format!(
            "citations were checked against {}, generated {} for {} ({} issues, {} pull requests); run `urzua refs refresh` to update it",
            snapshot_path,
            snapshot.generated_at,
            snapshot.repository,
            snapshot.issues.len(),
            snapshot.pulls.len(),
        ),
        detail: None,
    }
}

/// Stage 3a: the `Main` and `AfterRules` phases. `AfterRules` judges whether
/// the configuration reached what it declared (`MILE-106`), which is only
/// answerable once every other rule has reported.
fn run_rules(context: &Context) -> (Vec<RuleExecution>, Vec<Finding>) {
    let (may_exist, dir_exists) = probes(&context.repo_root);
    let texts =
        crate::file_texts::FileTexts::new(context.repo_root.clone(), &context.session.config);
    let read_text = |p: &str| texts.get(p);
    let mut executions = Vec::new();
    let mut findings = Vec::new();
    // `status.waived-item-stale` judges an expiry date against the run's day
    // (`ADR-96` section 3).
    let today = urzua_io::today();
    let main = context.rule_ctx(
        &may_exist,
        &dir_exists,
        &read_text,
        rules::RunState {
            today: &today,
            ..rules::RunState::empty()
        },
    );
    for (exec, rule_findings) in run_phase(context, rules::Phase::Main, &main) {
        executions.push(exec);
        findings.extend(rule_findings);
    }
    let after_rules = context.rule_ctx(
        &may_exist,
        &dir_exists,
        &read_text,
        rules::RunState {
            executions: &executions,
            ..rules::RunState::empty()
        },
    );
    let results = run_phase(context, rules::Phase::AfterRules, &after_rules);
    for (exec, rule_findings) in results {
        executions.push(exec);
        findings.extend(rule_findings);
    }
    (executions, findings)
}

/// One phase of rules. A proposed record (`--stdin-path`) runs only the rules
/// that can report on a record (`MILE-191`).
fn run_phase(
    context: &Context,
    phase: rules::Phase,
    ctx: &rules::RuleCtx<'_>,
) -> Vec<(RuleExecution, Vec<Finding>)> {
    rules::run_phase_with(
        phase,
        ctx,
        &rules::PhasePlan {
            record_only: context.record_only,
            selected: context.selected.as_ref(),
        },
    )
}

/// The two filesystem probes a rule may make.
fn probes(repo_root: &Path) -> (impl Fn(&Path) -> bool, impl Fn(&str) -> bool) {
    let (a, b) = (repo_root.to_path_buf(), repo_root.to_path_buf());
    (
        // A path that resolves outside the repository is never probed: it
        // reads as absent, not as "exists but untracked".
        // Memoized per path: thousands of locators name the same few hundred
        // files, and each confinement resolves every component of the path.
        {
            let seen = std::cell::RefCell::new(HashMap::<PathBuf, bool>::new());
            move |p: &Path| {
                if let Some(&known) = seen.borrow().get(p) {
                    return known;
                }
                let exists = urzua_io::confine_to_root(&a, p).is_ok()
                    && a.join(p).try_exists().unwrap_or(true);
                seen.borrow_mut().insert(p.to_path_buf(), exists);
                exists
            }
        },
        move |d: &str| b.join(d).is_dir(),
    )
}

/// Stage 3b: keep a finding by the anchor its rule declares
/// (`rules::Anchor`), under a path scope and under a diff, then relativize the
/// config path.
fn scope_findings(session: &Session, scope: &ReportScope, findings: &mut Vec<Finding>) {
    let config = &session.config;
    if !scope.requested.is_empty() {
        let narrowing = rules::Narrowing::Paths(&scope.requested);
        findings.retain(|f| rules::finding_in_scope(config, f, &narrowing));
    }
    if let (Some(_), Some(changes)) = (&scope.diff, &scope.changed) {
        let examined = |p: &Path| scope.in_scope.contains(p);
        let narrowing = rules::Narrowing::Diff {
            examined: &examined,
            changed: &changes.changed,
        };
        findings.retain(|f| rules::finding_in_scope(config, f, &narrowing));
    }
    // A proposed record reports the findings on that record alone: a finding
    // anchored to another file concerns something this edit does not touch. A
    // finding on a directory that holds it (a linked record directory) does.
    if let Some(p) = &scope.prospective {
        findings.retain(|f| p.path.starts_with(&f.file));
    }
    // The config rules were handed the loaded (absolute) path, so the same
    // finding differed by checkout (BUG-185). Relativized after the filters
    // above compare against the loaded path, and before waivers match on it.
    // A suggested edit to the configuration names the same file, so it is
    // relativized with the finding (`ADR-73`: `file` is repository-relative).
    let shown = crate::repo_path::shown(&session.repo_root, &session.config_path);
    for f in findings.iter_mut() {
        if f.file == session.config_path.as_path() {
            f.file = shown.clone();
        }
        if let Some(action) = f.suggested_action.as_mut() {
            if let Some(file) = action.target.file.as_mut() {
                if file == session.config_path.as_path() {
                    *file = shown.clone();
                }
            }
        }
    }
}

/// Stage 3c: the `AfterScoping` phase, judged against the findings as they
/// stand before any waiver applies and after every scope filter: a waiver is
/// stale only against a run that could have produced its finding (`MILE-168`).
fn run_after_scoping(
    context: &Context,
    scope: &ReportScope,
    (waivers, today): (&[urzua_core::waiver::Suppression], &str),
    executions: &mut Vec<RuleExecution>,
    findings: &mut Vec<Finding>,
) {
    let (may_exist, dir_exists) = probes(&context.repo_root);
    let texts =
        crate::file_texts::FileTexts::new(context.repo_root.clone(), &context.session.config);
    let read_text = |p: &str| texts.get(p);
    let whole_corpus = scope.whole_corpus();
    let reached = |p: &Path| whole_corpus || scope.in_scope.contains(p);
    let session = &context.session;
    let config_file = crate::discovery::relative_to_root(&session.repo_root, &session.config_path)
        .unwrap_or_else(|_| session.config_path.clone());
    let ctx = context.rule_ctx(
        &may_exist,
        &dir_exists,
        &read_text,
        rules::RunState {
            executions,
            findings,
            waivers,
            whole_corpus,
            reached: &reached,
            today,
            config_file: &config_file,
        },
    );
    let results = run_phase(context, rules::Phase::AfterScoping, &ctx);
    for (exec, rule_findings) in results {
        executions.push(exec);
        findings.extend(rule_findings);
    }
}

/// What the rules' own executions say beyond their findings: the lines an
/// `ignore_marker` excused, a rule's own `info_notes`, and a section rule that
/// reads a key no type declares.
fn execution_notices(
    config: &urzua_core::config::Config,
    executions: &[RuleExecution],
) -> Vec<Notice> {
    let mut notices = excused_line_notices(executions);
    notices.extend(unread_marker_notices(executions));
    notices.extend(unmatched_marker_notices(executions));
    notices.extend(executions.iter().flat_map(|e| {
        e.info_notes.iter().map(|line| Notice {
            severity: NoticeSeverity::Info,
            subject: e.rule.clone(),
            message: line.clone(),
            detail: None,
        })
    }));
    notices.extend(undeclared_section_key_notices(config, executions));
    notices
}

/// One warning per rule that read decided records and matched none of their
/// headings against its `amendment_marker`: a mistyped marker looks the same as
/// a corpus with no amendment (`MILE-88`, `ADR-101`).
fn unmatched_marker_notices(executions: &[RuleExecution]) -> Vec<Notice> {
    executions
        .iter()
        .filter_map(|e| {
            let population = e.population.as_ref()?;
            let examined = population.examined();
            (population.matched_headings() == Some(0) && examined > 0).then(|| Notice {
                severity: NoticeSeverity::Warning,
                subject: e.rule.clone(),
                message: format!(
                    "amendment_marker -- matched no heading in the {examined} decided record{} examined, so none was judged; check the pattern",
                    if examined == 1 { "" } else { "s" }
                ),
                detail: None,
            })
        })
        .collect()
}

/// A section rule enabled with no type declaring the key it reads passes
/// silently; this says so, one warning per rule (SPEC-2, `BUG-73`'s class). The
/// same fact is a `config.scope-matches-nothing` finding when that rule is on.
fn undeclared_section_key_notices(
    config: &urzua_core::config::Config,
    executions: &[RuleExecution],
) -> Vec<Notice> {
    rules::section_rules_reading_nothing_declared(config, executions)
        .into_iter()
        .map(|(rule, declaration)| Notice {
            severity: NoticeSeverity::Warning,
            subject: "rule-reads-nothing-declared".to_string(),
            message: rules::undeclared_section_key_message(rule, declaration),
            detail: None,
        })
        .collect()
}

/// The status and the examined count, with the notice that explains an empty
/// diff. A diff in which no governed record changed and nothing reaches one
/// was asked about nothing and found nothing: `ok`, not `not-run`.
fn status_and_examined(
    session: &Session,
    scope: &ReportScope,
    executions: &[RuleExecution],
    findings: &[Finding],
    (notices, has_unmatched): (&mut Vec<Notice>, bool),
    (base, selection): (Option<&str>, Option<&[String]>),
) -> (urzua_core::report::ReportStatus, usize) {
    let records: std::collections::BTreeSet<&Path> = session
        .records
        .iter()
        .map(|r| r.path.as_path())
        .filter(|p| scope.in_scope.contains(*p))
        .collect();
    let examined = records.len();
    let judged_paths = changed_paths_judged(executions);
    let files = records.union(&judged_paths).count();
    let empty_diff = scope
        .diff
        .as_ref()
        .is_some_and(|d| examined == 0 && d.whole_corpus_reason.is_none());
    if let Some(d) = scope.diff.as_ref().filter(|_| empty_diff) {
        notices.push(empty_diff_notice(
            scope.reached_before_narrowing,
            (d.changed_paths.len(), judged_paths.len()),
            base.unwrap_or_default(),
        ));
    }
    let empty_corpus = examined == 0 && corpus_has_no_record_yet(session);
    if empty_corpus {
        let untracked = notices
            .iter()
            .any(|n| n.subject == crate::discovery::NOTICE_UNTRACKED_SKIPPED);
        notices.push(empty_corpus_notice(untracked));
    }
    let active = findings.iter().filter(|f| f.waived.is_none());
    let blocking = active.clone().any(|f| f.severity == FindingSeverity::Error);
    let status = derive_status(
        blocking,
        empty_diff || empty_corpus,
        examined,
        executions,
        &|rule| {
            session.config.rules.contains_key(rule)
                || selection.is_some_and(|s| s.iter().any(|r| r == rule))
        },
        active.count(),
    );
    // With nothing examined and an argument that selected nothing, that
    // argument's own notice is the reason; a second one would say it twice.
    if status == urzua_core::report::ReportStatus::NotRun && !(examined == 0 && has_unmatched) {
        notices.push(not_run_reason(examined));
    }
    (status, files)
}

/// The changed paths a diff-scoped rule reached a verdict about: files a run
/// examined though they are not records (`ADR-106` amendment of 2026-12-11).
fn changed_paths_judged(executions: &[RuleExecution]) -> std::collections::BTreeSet<&Path> {
    executions
        .iter()
        .filter(|e| e.status == urzua_core::report::RuleStatus::Ran)
        .filter(|e| {
            e.population
                .as_ref()
                .is_some_and(|p| p.unit() == urzua_core::report::PopulationUnit::ChangedPath)
        })
        .flat_map(|e| e.examined_paths.iter().map(|p| p.as_path()))
        .collect()
}

/// Whether every declared record directory is there and holds no record yet: the
/// state `urzua init` leaves a new repository in. A directory that is missing, or
/// one holding a file the type could not read as a record (a prefix that matches
/// no filename), is not this state: those still report `not-run`, so a
/// misdeclared type is never read as an empty one.
fn corpus_has_no_record_yet(session: &Session) -> bool {
    let types = &session.config.record_types;
    if types.is_empty() || !session.records.is_empty() {
        return false;
    }
    let hidden = |p: &std::path::Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'))
    };
    types
        .values()
        .all(|rt| rt.all_dirs().all(|d| session.repo_root.join(d).is_dir()))
        && !session
            .discovered
            .paths
            .iter()
            .any(|p| !hidden(p) && types.values().any(|rt| rt.holds_path(p)))
}

fn empty_corpus_notice(untracked: bool) -> Notice {
    let message = if untracked {
        "no tracked record exists yet under any declared record type directory, so no record was examined; \
         `ok` here means the configuration loads and every declared directory is there, not that a record \
         was judged. The untracked records named in discovery.untracked-skipped are examined once staged (`git add`)"
    } else {
        "no record exists yet under any declared record type directory, so no record was examined; \
         `ok` here means the configuration loads and every declared directory is there, not that a record \
         was judged. `urzua new` writes the first record"
    };
    Notice {
        severity: NoticeSeverity::Info,
        subject: "empty-corpus".to_string(),
        message: message.to_string(),
        detail: None,
    }
}

/// Why a full report is `not-run`: a report that established nothing says so in
/// the JSON, not only in its exit code (`ADR-46`). The unmatched-argument
/// notices name which argument; this one names what the run lacked.
fn not_run_reason(examined: usize) -> Notice {
    let message = if examined == 0 {
        "no record was examined, so nothing was established: no record is in scope (a path argument matched no record, or the configuration declares no record to read)"
    } else {
        "no rule looked at a record, so nothing was established: every rule in the run was disabled, not selected or not applicable to this run (see rules_executed)"
    };
    Notice {
        severity: NoticeSeverity::Warning,
        subject: "not-run".to_string(),
        message: message.to_string(),
        detail: None,
    }
}

/// A path argument that selects no record is reported (last in the notices), whether or not another
/// argument matched: a declared input that matches nothing is never dropped in
/// silence (`ADR-23`). A diff run narrows by the diff as well, so this reads the
/// parsed records the argument could name, before any narrowing.
fn unmatched_path_notices(session: &Session, scope: &ReportScope) -> Vec<Notice> {
    scope
        .requested
        .iter()
        .filter(|requested| {
            !session
                .records
                .iter()
                .any(|record| record.path.starts_with(requested))
        })
        .map(|requested| {
            let what = if session.repo_root.join(requested).is_dir() {
                format!("the directory '{}' holds no record", requested.display())
            } else {
                format!("'{}' is not a record", requested.display())
            };
            Notice {
                severity: NoticeSeverity::Warning,
                subject: "scope".to_string(),
                message: format!(
                    "the path argument {what}, so it selects nothing; a path names a record file or a directory that holds one"
                ),
                detail: None,
            }
        })
        .collect()
}

fn empty_diff_notice(
    reached_before_narrowing: usize,
    (changed_paths, judged_paths): (usize, usize),
    base: &str,
) -> Notice {
    let examined = if judged_paths == 0 {
        "nothing was examined".to_string()
    } else {
        format!("no record was examined; a diff rule judged {judged_paths} changed path(s)")
    };
    let message = if reached_before_narrowing > 0 {
        format!(
            "the path argument excluded all {reached_before_narrowing} record(s) the change since {base} reached (changed or dependent); {examined}"
        )
    } else {
        format!(
            "no governed record changed since {base} ({changed_paths} changed path(s), none a record or the configuration); {examined}"
        )
    };
    Notice {
        severity: NoticeSeverity::Info,
        subject: "scope".to_string(),
        message,
        detail: None,
    }
}

/// `citation.issue-exists`'s `issue_refs`, when the rule is enabled.
fn issue_refs_declaration(
    config: &urzua_core::config::Config,
) -> Option<&urzua_core::config::IssueRefs> {
    config
        .rules
        .get(rules::RULE_CITATION_ISSUE_EXISTS)
        .filter(|s| s.level != urzua_core::config::RuleLevel::Off)
        .and_then(|s| s.issue_refs.as_ref())
}

/// The snapshot `citation.issue-exists` judges against, or why it cannot be
/// used. When the rule is not enabled nothing is read.
fn load_refs_snapshot(
    config: &urzua_core::config::Config,
    repo_root: &std::path::Path,
) -> Result<urzua_core::refs_snapshot::RefsSnapshot, String> {
    let Some(refs) = issue_refs_declaration(config) else {
        return Err("not enabled".to_string());
    };
    let path = repo_root.join(&refs.snapshot);
    urzua_io::confine_to_root(repo_root, &path)?;
    let text = urzua_io::read_to_string(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("{} does not exist", refs.snapshot)
        } else {
            format!("{} could not be read: {e}", refs.snapshot)
        }
    })?;
    let parsed: urzua_core::refs_snapshot::RefsSnapshot = serde_json::from_str(&text)
        .map_err(|e| format!("{} is not a valid snapshot: {e}", refs.snapshot))?;
    urzua_core::refs_snapshot::validate_snapshot(parsed, &refs.repository)
        .map_err(|why| format!("{} {why}", refs.snapshot))
}

/// The pins a `--base` diff recomputed on merge (`MILE-284`): every row
/// `urzua fix --conflicts` wrote that the base copy lacks, so a reviewer sees
/// each pin no person gave a reason for.
fn merge_recomputed_notice(
    session: &Session,
    changed: &urzua_io::GitChanges,
    base_text: &HashMap<PathBuf, String>,
) -> Option<Notice> {
    let mut items: Vec<String> = Vec::new();
    let mut paths: Vec<&PathBuf> = changed.changed.iter().collect();
    paths.sort();
    for path in paths {
        let Some(now) = session.full_text.get(path) else {
            continue;
        };
        let then = base_text.get(path).map(String::as_str).unwrap_or_default();
        for row in now.lines().filter(|l| !then.lines().any(|t| t == *l)) {
            if let Some(locators) = urzua_core::conflicts::merge_row_locators(row) {
                items.push(format!("{} ({})", path.display(), locators.join(", ")));
            }
        }
    }
    (!items.is_empty()).then(|| Notice {
        severity: NoticeSeverity::Warning,
        subject: urzua_core::report::PINS_RECOMPUTED_ON_MERGE.to_string(),
        message: format!(
            "{} recomputed on merge by urzua fix --conflicts, with no reason written by a person: {}; confirm each merged pin in review",
            if items.len() == 1 { "1 record's pins were".to_string() } else { format!("{} records' pins were", items.len()) },
            items.join("; ")
        ),
        detail: None,
    })
}

/// The pins a pull request moved to another locator or removed with a tool row
/// (`urzua fix --pin --replace` / `--remove`): the rule accepts each, and this
/// notice puts every evidence swap in front of the reviewer without reading
/// the log rows. First pins are not listed.
fn pins_replaced_notice(
    session: &Session,
    changed: &urzua_io::GitChanges,
    base_text: &HashMap<PathBuf, String>,
) -> Option<Notice> {
    use urzua_core::fix::pin::{parse_removed_row, parse_replaced_row};
    let mut items: Vec<String> = Vec::new();
    let mut paths: Vec<&PathBuf> = changed.changed.iter().collect();
    paths.sort();
    for path in paths {
        let Some(now) = session.full_text.get(path) else {
            continue;
        };
        let then = base_text.get(path).map(String::as_str).unwrap_or_default();
        for row in now.lines().filter(|l| !then.lines().any(|t| t == *l)) {
            if let Some(r) = parse_replaced_row(row) {
                items.push(format!(
                    "{}: {}@{} replaced by {}@{}",
                    path.display(),
                    r.from_locator,
                    r.from_hash.get(..12).unwrap_or(&r.from_hash),
                    r.to_locator,
                    r.to_hash.get(..12).unwrap_or(&r.to_hash)
                ));
            } else if let Some((locator, hash)) = parse_removed_row(row) {
                items.push(format!(
                    "{}: {locator}@{} removed",
                    path.display(),
                    hash.get(..12).unwrap_or(&hash)
                ));
            }
        }
    }
    (!items.is_empty()).then(|| Notice {
        severity: NoticeSeverity::Warning,
        subject: "pins-replaced-or-removed".to_string(),
        message: format!(
            "this change replaced or removed pinned evidence with urzua fix --pin: {}; confirm in review that the record's claim rests on what is pinned now",
            items.join("; ")
        ),
        detail: None,
    })
}

#[cfg(test)]
mod selection_tests {
    use super::selection_wants as wanted;

    #[test]
    fn a_selection_wants_only_the_rules_it_names_and_no_selection_wants_all() {
        let only = vec!["header.required-fields".to_string()];
        assert!(wanted(None, &["embodiment.back-pointer-resolution"]));
        assert!(!wanted(
            Some(&only),
            &[
                "embodiment.back-pointer-resolution",
                "embodiment.consistency"
            ]
        ));
        assert!(wanted(Some(&only), &["header.required-fields"]));
    }
}
