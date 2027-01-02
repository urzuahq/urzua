//! `urzua fix --from-commit <rev>`: the evidence a closing trailer implies.
//! The declared trailers of one commit name records; the files the commit
//! changed that the declared source paths class as code or test become
//! `code:` and `test:` locators on each named record, pinned through the same
//! path and attributed row as `urzua fix --pin`. Status is never touched: the
//! next `urzua fix --apply` computes it from the evidence written here.

use std::path::{Path, PathBuf};

use urzua_core::config::{Config, RelationRole};
use urzua_core::fix::evidence_add::add_locators;
use urzua_core::fix::{PinRead, RecordForm};
use urzua_core::locator::{self, Locator};
use urzua_core::record::Record;
use urzua_core::report::{FixFailure, Notice, NoticeSeverity};
use urzua_core::reverify::{
    apply_reverify, review_locators, FirstPin, LocatorsReview, ReverifyPlan,
};
use urzua_core::rules::{self, evidence_text, relation_field_name};

use super::fix_conflicts::read_for_edit;
use super::fix_pin::{first_pin_categories, PinEntryReport, PinOutcome, Write};
use crate::session::Session;

/// One record a trailer names and the locators the commit proposes for it.
pub(crate) struct Target {
    pub record: PathBuf,
    pub proposed: Vec<String>,
}

/// What the commit's trailers and changed files ask for.
pub(crate) struct Plan {
    /// False when no trailer key is declared: nothing was read.
    pub declared: bool,
    pub targets: Vec<Target>,
    pub failed: Vec<FixFailure>,
    pub notices: Vec<Notice>,
}

fn notice(severity: NoticeSeverity, message: String) -> Notice {
    Notice {
        severity,
        subject: "fix.from-commit".to_string(),
        message,
        detail: None,
    }
}

/// The `code:` and `test:` entries for the changed `files`, by the declared
/// `embodiment.back-pointer-resolution` paths: a file under `back_pointer_paths`
/// is test evidence when it is under `test_paths` and code evidence otherwise;
/// any other file is not evidence the repository declared a class for.
fn classify(
    config: &Config,
    repo_root: &Path,
    files: &[PathBuf],
    notices: &mut Vec<Notice>,
) -> Vec<String> {
    let opts = config.enabled_rule_opts::<rules::LocatorMechanismOpts>(
        rules::RULE_EMBODIMENT_BACK_POINTER_RESOLUTION,
    );
    let Some(opts) = opts.filter(|o| !o.back_pointer_paths.is_empty()) else {
        notices.push(notice(
            NoticeSeverity::Warning,
            format!(
                "{} declares no `back_pointer_paths`, so none of the {} changed file(s) can be classed as code or test; no locator is proposed",
                rules::RULE_EMBODIMENT_BACK_POINTER_RESOLUTION,
                files.len()
            ),
        ));
        return Vec::new();
    };
    let (mut entries, mut outside, mut missing) = (Vec::new(), 0, 0);
    for file in files {
        if !opts
            .back_pointer_paths
            .iter()
            .any(|e| rules::path_is_published(file, e))
        {
            outside += 1;
        } else if !repo_root.join(file).is_file() {
            missing += 1;
        } else {
            let test = opts
                .test_paths
                .iter()
                .any(|e| rules::path_matches_entry(file, e));
            let category = if test { "test" } else { "code" };
            entries.push(format!("{category}:{}", file.display()));
        }
    }
    notices.push(notice(
        NoticeSeverity::Info,
        format!(
            "{} changed file(s): {} proposed as locators, {outside} outside `back_pointer_paths`, {missing} not in the working tree",
            files.len(),
            entries.len()
        ),
    ));
    entries
}

/// The entries of `proposed` the record's evidence does not already cite.
fn not_cited(record: &Record, config: &Config, proposed: &[String]) -> Vec<String> {
    let field = relation_field_name(config, &record.record_type, RelationRole::EmbodimentLocator);
    let cited: Vec<(String, String)> = evidence_text(record, field)
        .map(|v| locator::realized_by_evidence(&v, &config.embodiment))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| Some((e.category, e.parsed.ok()?.path)))
        .collect();
    proposed
        .iter()
        .filter(|p| {
            let (category, path) = p.split_once(':').unwrap_or_default();
            !cited.iter().any(|(c, q)| c == category && q == path)
        })
        .cloned()
        .collect()
}

/// Reads `rev`'s declared trailers and changed files into per-record targets.
pub(crate) fn plan(session: &Session, rev: &str) -> Result<Plan, String> {
    let (repo_root, config) = (&session.repo_root, &session.config);
    let mut plan = Plan {
        declared: true,
        targets: Vec::new(),
        failed: Vec::new(),
        notices: Vec::new(),
    };
    let sha = urzua_io::resolve_commit(repo_root, rev)?;
    let keys = config
        .enabled_rule_opts::<rules::ClaimOpts>(rules::RULE_CLAIM_STATUS_AGREEMENT)
        .map(|o| o.trailers)
        .unwrap_or_default();
    if keys.is_empty() {
        plan.declared = false;
        plan.notices.push(notice(
            NoticeSeverity::Warning,
            format!(
                "no commit trailer is declared (`{}` option `trailers`), so no commit message was read and nothing was proposed for {rev}",
                rules::RULE_CLAIM_STATUS_AGREEMENT
            ),
        ));
        return Ok(plan);
    }
    if urzua_io::resolve_commit(repo_root, "HEAD").ok().as_deref() != Some(sha.as_str()) {
        plan.notices.push(notice(
            NoticeSeverity::Warning,
            format!("{rev} is not the checked-out commit: locators are pinned to the working tree, which may differ from {rev}"),
        ));
    }
    let (commit, trailers) =
        urzua_io::commit_trailers_of(repo_root, rev).map_err(|e| e.to_string())?;
    let claims = rules::trailer_claims(
        &[rules::CommitTrailers {
            commit: commit.clone(),
            trailers,
        }],
        &keys,
    );
    plan.notices.push(notice(
        NoticeSeverity::Info,
        format!(
            "commit {commit}: {} trailer claim(s) under {}",
            claims.len(),
            keys.join(", ")
        ),
    ));
    let files = urzua_io::commit_changed_files(repo_root, rev).map_err(|e| e.to_string())?;
    let proposed = classify(config, repo_root, &files, &mut plan.notices);
    let (index, _) = rules::build_index_reporting_collisions(&session.records);
    for (label, reference) in claims {
        let Some(record) = index.get(&urzua_core::values::RecordId::new(&reference)) else {
            plan.failed.push(FixFailure {
                record: PathBuf::from(&reference),
                error: format!(
                    "{label}: the trailer names {reference}, which resolves to no record"
                ),
            });
            continue;
        };
        if plan.targets.iter().any(|t| t.record == record.path) {
            continue;
        }
        let proposed = not_cited(record, config, &proposed);
        plan.targets.push(Target {
            record: record.path.clone(),
            proposed,
        });
    }
    Ok(plan)
}

/// The record's content with `proposed` added, and the first pins of exactly
/// those locators.
pub(super) struct Staged {
    pub(super) text: String,
    pub(super) review: LocatorsReview,
    pub(super) pins: Vec<FirstPin>,
}

fn stage(
    content: &str,
    record: &Record,
    proposed: &[String],
    config: &Config,
    read: &dyn Fn(&Locator) -> PinRead,
) -> Result<Staged, String> {
    let field = relation_field_name(config, &record.record_type, RelationRole::EmbodimentLocator);
    let form = RecordForm::of(config, &record.record_type);
    let text = add_locators(content, &form, field, proposed)?;
    pin_proposed(text, record, proposed, config, read)
}

/// The review of `text`, and the first pins of the `proposed` locators in it.
pub(super) fn pin_proposed(
    text: String,
    record: &Record,
    proposed: &[String],
    config: &Config,
    read: &dyn Fn(&Locator) -> PinRead,
) -> Result<Staged, String> {
    let edited = crate::discovery::parse_prospective_record(config, &record.path, &text)?;
    let review = review_locators(&edited, config, &first_pin_categories(config), read);
    let pins: Vec<FirstPin> = FirstPin::from_review(&review.locators)
        .into_iter()
        .filter(|p| proposed.contains(&format!("{}:{}", p.category, p.spelling)))
        .collect();
    if pins.is_empty() {
        return Err(format!("nothing could be pinned: {}", proposed.join(", ")));
    }
    Ok(Staged { text, review, pins })
}

/// Adds `proposed` to `record`'s evidence field and gives each its first pin,
/// listing it (`write` is `None`) or writing it with the attributed row.
pub(super) fn add_and_pin(
    record: &Record,
    proposed: &[String],
    ctx: (&Path, &Config),
    read: &dyn Fn(&Locator) -> PinRead,
    write: Option<&Write<'_>>,
) -> PinOutcome {
    let (repo_root, config) = ctx;
    let entry = |pins: Vec<String>, action| PinEntryReport {
        record: record.path.clone(),
        action,
        pins,
        added: proposed.to_vec(),
        not_pinned: Vec::new(),
        creates_revision_log: false,
        still_cited_by_items: Vec::new(),
    };
    if proposed.is_empty() {
        return Ok(Some(entry(Vec::new(), "unchanged")));
    }
    let content = read_for_edit(repo_root, &record.path)?;
    let staged = stage(&content, record, proposed, config, read)?;
    if let Some(w) = write {
        let form = RecordForm::of(config, &record.record_type);
        w.apply(record, |text, (today, att, reason)| {
            let s = stage(text, record, proposed, config, read)?;
            let plan = ReverifyPlan {
                review: &s.review,
                pins: &s.pins,
                repins: &[],
                renewal: None,
            };
            apply_reverify(&s.text, &plan, today, att, reason, &form)
        })?;
    }
    let pins = staged
        .pins
        .iter()
        .map(|p| format!("{}@sha256:{}", p.display, p.hash))
        .collect();
    Ok(Some(entry(pins, "add-and-pin")))
}
