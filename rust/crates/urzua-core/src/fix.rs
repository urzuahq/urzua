//! `urzua fix` detect mode (ADR-0015 §3): read-only, emits one entry per
//! repairable fact. Apply mode (`--ids`, `--by`, `--force`) is not built
//! yet -- it needs real file mutation, identity resolution, and a
//! revision-log write-path, each its own piece of work. Detect mode alone
//! is "a real Phase 1 feature" per ADR-0015, not a stub.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::config::{Config, RelationRole};
use crate::line_edit::{table_row_prefix, LineDoc};
use crate::record::Record;
use crate::report::{census, Outcome, Population, PopulationUnit};
use crate::rules::{
    compute_embodiment, evidence_text, find_revision_log_entries, relation_field_name,
    DeliveryContext,
};
use crate::status_model::StatusDecl;

/// One mechanically-detected disagreement between a record's stated value
/// and what the tool computes -- the same shape RFC-0008 §3 specifies for
/// `urzua fix`'s detect-mode output.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Repair {
    pub record: std::path::PathBuf,
    pub field: String,
    /// The 1-based line of the stated field in the content examined (the file,
    /// or the proposed content under `--stdin-path`), so an editor hook can
    /// place the repair without parsing the record (`MILE-159`).
    pub line: usize,
    pub current_value: String,
    pub computed_value: String,
    /// RFC-0008 §2's repair tiers: 1 recomputes in place, 2 completes a
    /// half-stated relation additively (`MILE-287`).
    pub tier: u8,
    /// The evidence the computation read, named in the record it produces
    /// (RFC-0008 §6) -- a reader can disagree with the derivation, not just
    /// trust it.
    pub evidence: String,
    /// Set when the repair writes the missing other half of a declared
    /// relation rather than recomputing a value (`MILE-287`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inverse: Option<InverseOf>,
}

pub mod evidence_add;
pub mod inverse;
pub mod new_log;
pub mod pin;

/// What an inverse repair answers: the claim that asks for it, and the
/// `Status` the repair leaves alone.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct InverseOf {
    pub claimant: std::path::PathBuf,
    pub claimant_field: String,
    /// The field is not written in the record yet, so the repair adds its line.
    pub field_absent: bool,
    /// The ids the repair adds, written in the field's own form.
    pub ids: Vec<String>,
    /// The record's status field, which the repair never writes.
    pub status_field: String,
    pub status: String,
}

/// Tier 1 repairs for `Embodiment`: the only tool-writable field this MVP
/// knows about (ADR-0018). Every other field stays permanently
/// hand-authored (RFC-0008 §1's eligibility test).
///
/// The candidate is the *pair*: a repair needs both `Embodiment` and
/// `Realized-by`, so a record carrying only one of them is handed to this
/// function and reaches no verdict -- `Absent`, not a candidate that never
/// existed. Every loaded record is eligible; `fix` has no config-declared
/// field set to filter against the way `check`'s rules do, so unlike
/// `embodiment_consistency` this reads every record rather than a declared
/// slot.
///
/// Returns the population alongside the repairs found, so a caller can
/// distinguish "examined some, found nothing to repair" from "examined
/// nothing" -- the same no-silent-no-op discipline `check` follows.
pub fn detect_repairs(
    records: &[Record],
    config: &Config,
    drifted: &HashSet<PathBuf>,
    fresh_drift: &HashSet<PathBuf>,
    ctx: &DeliveryContext<'_>,
) -> (Population, Vec<Repair>) {
    let mut repairs = Vec::new();
    let scan = RepairScan {
        config,
        sticky: crate::rules::sticky_states(config),
        drifted,
        fresh_drift,
        ctx,
    };
    let delivery_types = crate::rules::statuses_by_type(config);
    let population = census(PopulationUnit::Record, records.iter().collect(), |record| {
        // A rule's `types:` holds for `fix` as for `check`: a record of a type
        // the rule does not judge gets no repair of what that rule judges.
        let judges = |rule| config.rule_judges_type(rule, &record.record_type);
        let (embodiment, repair) = if judges(crate::rules::RULE_EMBODIMENT_CONSISTENCY) {
            scan.embodiment(record)
        } else {
            (Outcome::OutOfTypes, None)
        };
        repairs.extend(repair);
        // `Status` against delivery evidence (`MILE-183`): the one case with a
        // single correct value is repaired; the reverse is `unevidenced_successes`.
        let (status, repair) = match delivery_types.get(&record.record_type) {
            _ if !judges(crate::rules::RULE_STATUS_DELIVERY_AGREEMENT) => {
                (Outcome::OutOfTypes, None)
            }
            Some(decl) if decl.delivery.is_some() => scan.status(record, decl),
            _ => (Outcome::Absent, None),
        };
        repairs.extend(repair);
        if embodiment == Outcome::Examined || status == Outcome::Examined {
            Outcome::Examined
        } else if embodiment != Outcome::Absent {
            embodiment
        } else {
            status
        }
    });

    (population, repairs)
}

/// What `detect_repairs` reads for every record, gathered so each repair kind
/// is a method rather than a closure over six captures.
struct RepairScan<'a> {
    config: &'a Config,
    sticky: HashSet<&'a str>,
    drifted: &'a HashSet<PathBuf>,
    fresh_drift: &'a HashSet<PathBuf>,
    ctx: &'a DeliveryContext<'a>,
}

impl RepairScan<'_> {
    /// The `Embodiment` repair of one record, if it needs one.
    fn embodiment(&self, record: &Record) -> (Outcome, Option<Repair>) {
        let config = self.config;
        let back_pointed = self.ctx.back_pointed;
        let state_field =
            relation_field_name(config, &record.record_type, RelationRole::EmbodimentState);
        let locator_field =
            relation_field_name(config, &record.record_type, RelationRole::EmbodimentLocator);
        let Some(stated) = record.header.get(state_field) else {
            return (Outcome::Absent, None);
        };
        // A sticky state is a human's; there is nothing to recompute (`MILE-148`).
        if self.sticky.contains(stated.trim()) {
            return (Outcome::Examined, None);
        }
        let cited_by_code = back_pointed.code.contains(&record.path);
        let cited_by_test = back_pointed.test.contains(&record.path);
        // No `Realized-by` is repaired only when a back-pointer cites the
        // record, as `embodiment.consistency` judges it (`MILE-149`).
        // The union of `Realized-by` and the Done-means item clauses
        // (`ADR-96` section 5).
        let realized_by_text = evidence_text(record, locator_field);
        let realized_by_value = realized_by_text.as_deref();
        if realized_by_value.is_none() && !(cited_by_code || cited_by_test) {
            return (Outcome::Absent, None);
        }

        // Drift (ADR-32) is computed by the caller from git history and
        // handed in as plain data, the same shape `embodiment_consistency`
        // takes, so this function stays pure (MILE-15).
        // Only locators that resolve are evidence: a path that is not there
        // must not lift the tier (`embodiment.locator-exists` reports it).
        let (resolving, unresolved) = match realized_by_value {
            Some(value) => crate::rules::resolving_realized_by(value, locator_field, self.ctx.env),
            None => Default::default(),
        };
        let computed = compute_embodiment(
            &config.embodiment,
            &resolving,
            self.drifted.contains(&record.path),
            cited_by_code,
            cited_by_test,
        );
        let stated = stated.trim();
        // Fresh drift (`drift_grace_days`) never flips a stated `Drift detected`.
        let keeps_stated_drift =
            self.fresh_drift.contains(&record.path) && config.embodiment.is_drift(stated);
        let repair = (stated != computed && !keeps_stated_drift).then(|| Repair {
            record: record.path.clone(),
            field: state_field.to_string(),
            line: field_line(record, state_field),
            current_value: stated.to_string(),
            computed_value: computed.to_string(),
            tier: 1,
            evidence: match realized_by_value {
                Some(value) if unresolved.is_empty() => format!("{locator_field}: {value}"),
                Some(value) => format!(
                    "{locator_field}: {value} (not counted, does not resolve: {})",
                    unresolved.join(", ")
                ),
                None => format!(
                    "no {locator_field} field; cited by {} back-pointers",
                    if cited_by_test { "test" } else { "source" }
                ),
            },
            inverse: None,
        });
        (Outcome::Examined, repair)
    }

    /// The `Status` repair of one record whose type declares delivery evidence.
    fn status(&self, record: &Record, decl: &StatusDecl) -> (Outcome, Option<Repair>) {
        let judged = match crate::rules::judge_delivery(record, self.config, decl, self.ctx) {
            Ok(judged) => judged,
            Err(outcome) => return (outcome, None),
        };
        // `fix` never downgrades a `success` status (`DoneWithUnresolvedItems`
        // is reported, not written), and writes `partial_status` only to a
        // record that is not derived-blocked (`ADR-96` sections 2 and 7).
        let repaired = match judged.disagreement.clone() {
            Some(crate::rules::DeliveryDisagreement::DeliveredButNotDone { set_status }) => {
                Some(set_status)
            }
            Some(crate::rules::DeliveryDisagreement::PartialButNotStarted {
                partial_status,
                blocked: false,
            }) => Some(partial_status),
            Some(crate::rules::DeliveryDisagreement::DeliveredThenSuperseded {
                superseded_status,
                ..
            }) => Some(superseded_status),
            _ => None,
        };
        let superseded = matches!(
            judged.disagreement,
            Some(crate::rules::DeliveryDisagreement::DeliveredThenSuperseded { .. })
        );
        let repair = repaired.map(|set_status| Repair {
            record: record.path.clone(),
            field: judged.status_field.clone(),
            line: field_line(record, &judged.status_field),
            current_value: judged.status.clone(),
            computed_value: set_status,
            tier: 1,
            evidence: if superseded {
                format!(
                    "{}, every item waived as superseded by a decision",
                    judged.evidence
                )
            } else {
                format!(
                    "{}, {} {}",
                    judged.evidence,
                    if judged.items.is_some() {
                        "lowest evidence tier"
                    } else {
                        "evidence tier"
                    },
                    judged.tier
                )
            },
            inverse: None,
        });
        (Outcome::Examined, repair)
    }
}

/// The records `fix --apply` leaves for `fix --rebaseline`: they drifted, a
/// pinned locator of theirs no longer hashes to its pin (`stale_pinned`), and
/// their stated state is not the drift state. `fix` reports them in a notice
/// instead of writing that state.
pub fn pinned_drift_records(
    records: &[Record],
    config: &Config,
    drifted: &HashSet<PathBuf>,
    stale_pinned: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    records
        .iter()
        .filter(|r| drifted.contains(&r.path) && stale_pinned.contains(&r.path))
        .filter(|r| {
            let state = relation_field_name(config, &r.record_type, RelationRole::EmbodimentState);
            r.header
                .get(state)
                .is_some_and(|s| !config.embodiment.is_drift(s.trim()))
        })
        .map(|r| r.path.clone())
        .collect()
}

/// The 1-based line of `field` in `record`'s header; `0` when it has none.
pub(crate) fn field_line(record: &Record, field: &str) -> usize {
    record
        .header
        .fields
        .iter()
        .find(|f| f.key.as_str() == field)
        .map_or(0, |f| f.line)
}

/// Records whose success `Status` has no delivery evidence (`MILE-183`). `fix`
/// does not downgrade them -- the repair is adding evidence, which only a person
/// or the delivering change can supply -- so they are reported, never written.
pub fn unevidenced_successes(
    records: &[Record],
    config: &Config,
    ctx: &DeliveryContext<'_>,
) -> Vec<crate::report::Notice> {
    let declared = crate::rules::statuses_by_type(config);
    records
        .iter()
        .filter(|record| {
            config.rule_judges_type(
                crate::rules::RULE_STATUS_DELIVERY_AGREEMENT,
                &record.record_type,
            )
        })
        .filter_map(|record| {
            let decl = declared.get(&record.record_type)?;
            let judged = crate::rules::judge_delivery(record, config, decl, ctx).ok()?;
            // A record whose items all resolve while a dependency is unfinished
            // computes to `partial_status` (`ADR-96`, amendment of 2026-11-07):
            // the notice names the dependency that caps it, and a finished
            // status above the cap is not downgraded.
            if let (None, Some(items)) = (&judged.disagreement, &judged.items) {
                if !items.capped_by.is_empty() {
                    let capped_at = decl
                        .delivery
                        .as_ref()
                        .and_then(|d| d.items.as_ref())
                        .map_or("", |i| i.partial_status.as_str());
                    let finished = decl.is_success(&judged.status);
                    let message = if finished {
                        format!(
                            "{} is '{}' but every item resolves and {} is unfinished, so the status computes to '{capped_at}'; not downgraded -- finish the dependency, or reopen it to '{capped_at}' by hand",
                            judged.status_field,
                            judged.status,
                            items.capped_by.join(", ")
                        )
                    } else {
                        format!(
                            "{} '{}' agrees with the items: every item resolves, but {} is unfinished, which caps the status at '{capped_at}'",
                            judged.status_field,
                            judged.status,
                            items.capped_by.join(", ")
                        )
                    };
                    return Some(crate::report::Notice {
                        severity: if finished {
                            crate::report::NoticeSeverity::Warning
                        } else {
                            crate::report::NoticeSeverity::Info
                        },
                        subject: record.path.display().to_string(),
                        message,
                        detail: None,
                    });
                }
            }
            let message = match &judged.disagreement {
                Some(crate::rules::DeliveryDisagreement::SuccessWithoutEvidence) => format!(
                    "{} is '{}' with no delivery evidence (computes to '{}'); not downgraded -- add the evidence that delivered it",
                    judged.status_field, judged.status, judged.tier
                ),
                // `ADR-96`: `fix` never reopens a finished record; it names
                // what keeps the status from being right.
                Some(crate::rules::DeliveryDisagreement::DoneWithUnresolvedItems {
                    unresolved,
                    reopen_to,
                }) => format!(
                    "{} is '{}' but {} item(s) are unresolved ({}); not downgraded -- add the evidence, waive the item, or reopen it to '{reopen_to}' by hand",
                    judged.status_field,
                    judged.status,
                    unresolved.len(),
                    unresolved
                        .iter()
                        .map(|u| format!("item {} \"{}\": {}", u.n, u.text, u.cause))
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                _ => return None,
            };
            Some(crate::report::Notice {
                severity: crate::report::NoticeSeverity::Warning,
                subject: record.path.display().to_string(),
                message,
                detail: None,
            })
        })
        .collect()
}

/// How a stated value reads in prose: the value in code spans, or "no value"
/// when the field was empty, `null` or `~`.
fn describe_stated(value: &str) -> String {
    if value.is_empty() {
        "no value".to_string()
    } else {
        format!("`{value}`")
    }
}

/// A YAML value that states nothing: empty, `~` or `null` in any case.
fn is_empty_yaml_value(value: &str) -> bool {
    let v = value.trim();
    v.is_empty() || v == "~" || v.eq_ignore_ascii_case("null")
}

/// Replaces the value after `field:` on `line`, keeping everything before the
/// value (a `> ` prefix, the key and the spacing) byte for byte. `None` when the
/// line is not that field's own line or its value is not the stated one. A
/// stated value of `""` matches an empty, `~` or `null` value.
fn replace_field_value(line: &str, field: &str, stated: &str, computed: &str) -> Option<String> {
    let body = line.trim_start_matches(['>', ' ', '\t']);
    let rest = body.strip_prefix(field)?.strip_prefix(':')?;
    let quote = ['"', '\''].into_iter().find(|q| {
        !stated.is_empty()
            && rest
                .trim()
                .strip_prefix(*q)
                .and_then(|r| r.strip_suffix(*q))
                == Some(stated)
    });
    let matches = if stated.is_empty() {
        is_empty_yaml_value(rest)
    } else {
        rest.trim() == stated || quote.is_some()
    };
    if !matches {
        return None;
    }
    let computed = match quote {
        Some('\'') => format!("'{}'", computed.replace('\'', "\'\'")),
        Some(q) => format!(
            "{q}{}{q}",
            computed.replace('\\', "\\\\").replace('"', "\\\"")
        ),
        None => computed.to_string(),
    };
    let value_start = line.len() - rest.len();
    let gap: &str = &rest[..rest.len() - rest.trim_start().len()];
    let gap = if gap.is_empty() { " " } else { gap };
    Some(format!("{}{gap}{computed}", &line[..value_start]))
}

/// Where an attestation's identity came from (`ADR-89` section 5): a verified
/// `gh` login, a `--by` taken as given, or `git config user.name`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IdentitySource {
    GhVerified,
    Asserted,
    GitConfig,
}

impl IdentitySource {
    pub fn as_str(self) -> &'static str {
        match self {
            IdentitySource::GhVerified => "gh-verified",
            IdentitySource::Asserted => "asserted",
            IdentitySource::GitConfig => "git-config",
        }
    }
}

/// Whether an agent or a person ran the command (`ADR-89` section 5). It is
/// the caller's claim and not proof, with the same standing as `--by`; a run
/// that does not say is `unspecified`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActorKind {
    Agent,
    Human,
    #[default]
    Unspecified,
}

impl ActorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ActorKind::Agent => "agent",
            ActorKind::Human => "human",
            ActorKind::Unspecified => "unspecified",
        }
    }
}

/// Who a tool-authored revision row names, and on what footing (`ADR-89`
/// section 5): the name, where it came from, the caller's claim of who held
/// the command, and the verified login recorded beside an `asserted` name when
/// `gh` answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attestation {
    pub by: String,
    pub source: IdentitySource,
    pub actor: ActorKind,
    pub verified_login: Option<String>,
}

impl Attestation {
    pub fn new(by: &str, source: IdentitySource, actor: ActorKind) -> Self {
        Attestation {
            by: by.to_string(),
            source,
            actor,
            verified_login: None,
        }
    }

    /// The text inside a row's parentheses after `by` or `attested by`: the
    /// name, the identity source, the actor kind and, beside an `asserted`
    /// name, the login `gh` verified (`ADR-89` section 5).
    pub fn label(&self) -> String {
        let mut label = format!(
            "{}, identity: {}, actor: {}",
            self.by,
            self.source.as_str(),
            self.actor.as_str()
        );
        if let Some(login) = &self.verified_login {
            label.push_str(&format!(", verified login: {login}"));
        }
        label
    }

    /// The one-line rationale a re-baseline row ends with, worded by who
    /// attested: an agent's re-pin says a reviewer confirms it in the PR, a
    /// person's says the person re-verified it. No `|`, so it stays in its cell.
    pub fn rebaseline_why(&self) -> &'static str {
        match self.actor {
            ActorKind::Agent => "the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR.",
            ActorKind::Human => "the pinned evidence changed and a person re-verified that the claim still holds.",
            ActorKind::Unspecified => "the pinned evidence changed and the attesting actor re-verified that the claim still holds.",
        }
    }
}

/// Computes the new file content for applying one Tier-1 repair. Pure --
/// returns the new text; the caller performs the actual write, the identity
/// resolution, and the re-verification-before-write RFC-0008 §4 requires.
///
/// When the type requires a revision log (the default), refuses rather than
/// silently skipping the requirement if the record has no revision-log section
/// (its type's declared identity) to append to: ADR-0015's reversibility clause
/// depends on that entry existing. A type declared `revision_log: {required:
/// false}` (`MILE-159`) takes the field edit alone, with no row.
pub fn apply_repair(
    content: &str,
    repair: &Repair,
    today: &str,
    attestation: &Attestation,
    log_id: &crate::config::RevisionLogId,
    shape: &crate::config::RevisionLogShape,
    log_required: bool,
) -> Result<String, String> {
    let mut doc = LineDoc::parse(content);
    match &repair.inverse {
        Some(inv) if inv.field_absent => {
            insert_header_field(&mut doc, &repair.field, &repair.computed_value)?
        }
        Some(inv) => append_ids(&mut doc, &repair.field, &inv.ids)?,
        None => replace_stated(
            &mut doc,
            &repair.field,
            &repair.current_value,
            &repair.computed_value,
        )?,
    }

    if !log_required {
        return Ok(doc.to_string());
    }
    let edited_content = doc.to_string();
    let log = find_revision_log_entries(&edited_content, log_id, shape).ok_or_else(|| {
        format!(
            "record has no Revision log section (looked for {}) -- refusing to apply without one to record the change in (ADR-0015's reversibility requirement); declare revision_log: {{required: false}} on the type to apply without a log",
            log_id.describe()
        )
    })?;
    let log = log.map_err(|problem| problem.message)?;
    let Some(last_line) = log.append_after() else {
        return Err(NO_LOG_TABLE.to_string());
    };

    // The new row repeats the last table line's own prefix, so it lands
    // inside the table whether the log is a blockquote table or a plain one.
    let prefix = doc
        .line(last_line)
        .and_then(table_row_prefix)
        .unwrap_or("> ")
        .to_string();
    let narrative = match &repair.inverse {
        Some(inv) => format!(
            "Tool-authored (by {}): wrote `{}: {}`, the inverse that {} requires (stated {}). {} is not changed here.",
            attestation.label(),
            repair.field,
            repair.computed_value,
            repair.evidence,
            describe_stated(&repair.current_value),
            inv.status_field
        ),
        None => format!(
            "Tool-authored (by {}): recomputed `{}` from `{}` -- stated {} disagreed with the computed value `{}`.",
            attestation.label(),
            repair.field,
            repair.evidence,
            describe_stated(&repair.current_value),
            repair.computed_value
        ),
    };
    let new_row = log_row(&prefix, log.layout, shape, today, &narrative)?;
    doc.insert_after(last_line, new_row);

    Ok(doc.to_string())
}

const NO_LOG_TABLE: &str = "record's Revision log section has no table (a header row such as `| Date | Change | Class |` and its `|---|---|---|` separator) to append a row to";

/// Adds `field: value` as the last line of a front-matter header. Fails when
/// the record has no front matter, or already writes the field (it changed
/// since detect ran).
pub(crate) fn insert_header_field(
    doc: &mut LineDoc,
    field: &str,
    value: &str,
) -> Result<(), String> {
    if doc.line(1).map(str::trim_end) != Some("---") {
        return Err(format!(
            "could not add '{field}:' -- the record has no front-matter header to add it to"
        ));
    }
    let mut n = 2;
    while let Some(line) = doc.line(n) {
        if line.trim_end() == "---" {
            doc.insert_after(n - 1, format!("{field}: {value}"));
            return Ok(());
        }
        if line
            .strip_prefix(field)
            .is_some_and(|rest| rest.starts_with(':'))
        {
            return Err(format!(
                "'{field}:' is now written in the record -- it changed since detect ran"
            ));
        }
        n += 1;
    }
    Err(format!(
        "could not add '{field}:' -- the record's front-matter header is not closed"
    ))
}

/// Appends `ids` to the front-matter field `field`, in the form it is written
/// in: a flow list `[a]`, a block list of `- a` lines, a quoted scalar or a
/// plain one; a value that states nothing becomes the ids. Fails when the
/// field is gone or already names one of the ids (it changed since detect).
pub(crate) fn append_ids(doc: &mut LineDoc, field: &str, ids: &[String]) -> Result<(), String> {
    let changed = || format!("the record's '{field}:' changed since detect ran");
    let mut n = 2;
    let at = loop {
        let line = doc.line(n).ok_or_else(changed)?;
        if line.trim_end() == "---" {
            return Err(changed());
        }
        if line.strip_prefix(field).is_some_and(|r| r.starts_with(':')) {
            break n;
        }
        n += 1;
    };
    let line = doc.line(at).unwrap_or_default().to_string();
    let rest = line[field.len() + 1..].trim();
    let mut items_end = at;
    let mut indent = String::from("  ");
    while let Some(next) = doc.line(items_end + 1) {
        let body = next.trim_start();
        if !body.starts_with("- ") || next.len() == body.len() {
            break;
        }
        indent = next[..next.len() - body.len()].to_string();
        items_end += 1;
    }
    let mut written = rest.to_string();
    for k in at + 1..=items_end {
        written.push(' ');
        written.push_str(doc.line(k).unwrap_or_default());
    }
    let present =
        crate::rules::extract_references(&written.replace(['[', ']', '"', '\'', '-'], " "));
    if ids.iter().any(|id| {
        present
            .iter()
            .any(|p| crate::values::RecordId::new(p) == crate::values::RecordId::new(id))
    }) {
        return Err(changed());
    }
    let joined = ids.join(", ");
    if rest.is_empty() && items_end > at {
        for (i, id) in ids.iter().enumerate() {
            doc.insert_after(items_end + i, format!("{indent}- {id}"));
        }
        return Ok(());
    }
    let value = if is_empty_yaml_value(rest) || crate::values::is_no_value_sentinel(rest) {
        joined
    } else if let Some(inner) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        if inner.trim().is_empty() {
            format!("[{joined}]")
        } else {
            format!("[{}, {joined}]", inner.trim())
        }
    } else if let Some(q) = ['"', '\'']
        .into_iter()
        .find(|q| rest.len() > 1 && rest.starts_with(*q) && rest.ends_with(*q))
    {
        let inner = rest[1..rest.len() - 1].trim();
        if is_empty_yaml_value(inner) || crate::values::is_no_value_sentinel(inner) {
            format!("{q}{joined}{q}")
        } else {
            format!("{q}{inner}, {joined}{q}")
        }
    } else {
        format!("{rest}, {joined}")
    };
    doc.replace_line(at, format!("{field}: {value}"));
    Ok(())
}

/// `stated` with `ids` added beside what it names, in the form it is written in.
/// `None` when it holds text that names no record, which is not overwritten.
pub(crate) fn value_with_ids(stated: &str, ids: &[&str]) -> Option<String> {
    let ids = ids.join(", ");
    if is_empty_yaml_value(stated) || crate::values::is_no_value_sentinel(stated) {
        Some(ids)
    } else if crate::rules::extract_references(stated).is_empty() {
        None
    } else if let Some(inner) = stated.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        Some(format!("[{}, {ids}]", inner.trim()))
    } else {
        Some(format!("{stated}, {ids}"))
    }
}

/// Replaces the stated value on the field's own line.
pub(crate) fn replace_stated(
    doc: &mut LineDoc,
    field: &str,
    stated: &str,
    value: &str,
) -> Result<(), String> {
    // Edit by field position: the value after `Field:` on the field's own line,
    // never a substring match (an empty or null stated value is a substring of
    // everything and would be inserted at column 0).
    let (field_line, edited_line) = (1..)
        .map_while(|n| doc.line(n).map(|l| (n, l)))
        .find_map(|(n, line)| {
            replace_field_value(line, field, stated, value)
                .map(|edited| (n, edited))
        })
        .ok_or_else(|| {
            format!(
                "could not find a '{}:' line stating {} to edit -- the record may have changed since detect ran",
                field,
                describe_stated(stated)
            )
        })?;
    doc.replace_line(field_line, edited_line);
    Ok(())
}

/// The lines a scoped pin resolved to, shown to the reviewer so they diff
/// exactly those lines and see that the resolver found the right item
/// (`ADR-74` point 7).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PinSpan {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// What reading a pinned locator now gives (`ADR-74` point 9): the hash of
/// what it pins, with the span for a scoped pin; a scope that does not resolve
/// and why; or nothing, when the file cannot be read (a missing file is
/// `embodiment.locator-exists`' finding).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinRead {
    /// `files` is the files a directory or glob pin covers (`BUG-176`); empty
    /// for a file or a scope.
    Current {
        hash: String,
        span: Option<PinSpan>,
        files: Vec<String>,
    },
    Failed(String),
    Unreadable,
}

/// One pinned locator whose current content no longer matches its pin
/// (`MILE-181`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PinDrift {
    pub locator: String,
    pub recorded_hash: String,
    pub current_hash: String,
    /// The resolved span of a scoped pin; absent for a file-level one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<PinSpan>,
    /// The files a directory or glob pin covers now, for the reviewer; absent
    /// for a file or a scope.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// The locator as written before its pin, which the re-pin edits in place.
    #[serde(skip)]
    pub spelling: String,
}

/// A scoped pin that does not resolve, so cannot be re-pinned: re-hashing
/// "whatever is at the range now" would turn a deleted symbol into a silent
/// pass. Per pin, not per record; a rename is repaired by editing the scope.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FailedPin {
    pub record: PathBuf,
    pub locator: String,
    pub reason: String,
}

/// A record whose `Realized-by` carries one or more stale `@sha256:` pins: the
/// unit `urzua fix --rebaseline` lists and, on review, re-pins (`MILE-181`).
/// A record is the selector, as in `--ids`; all its stale pins move together
/// and one attributed revision row records them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Rebaseline {
    pub record: PathBuf,
    pub field: String,
    /// The 1-based line of the evidence field; `0` when the record has none and
    /// its pins sit only in Done-means item clauses (`ADR-96`).
    pub line: usize,
    pub pins: Vec<PinDrift>,
    /// The lines of the Done-means item clauses a stale pin sits on.
    #[serde(skip)]
    pub item_lines: Vec<usize>,
    /// The type's declared item section name, for messages (`ADR-96`).
    #[serde(skip)]
    pub items_section: String,
    /// Whether the record has no revision log and the re-pin creates one, in
    /// the type's declared shape, to hold its row.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub creates_revision_log: bool,
}

// Implements: ADR-67 (attributed re-baselining of a pin)
// Implements: ADR-74 (a scoped pin is re-pinned from its resolved span, and refused when it does not resolve)
/// Lists the records whose pinned locators changed. Pure: `read` is the CLI's
/// lookup of what a pinned locator hashes to now. A locator whose file cannot
/// be read is not a stale pin (`embodiment.locator-exists` reports it), an
/// unpinned locator has nothing to re-pin, and a scoped pin that no longer
/// resolves is listed as a failed pin with its reason, never re-pinned.
pub fn detect_rebaselines(
    records: &[Record],
    config: &Config,
    read: &dyn Fn(&crate::locator::Locator) -> PinRead,
) -> (Population, Vec<Rebaseline>, Vec<FailedPin>) {
    let (population, found, failed, _) = detect_rebaselines_examined(records, config, read);
    (population, found, failed)
}

/// [`detect_rebaselines`] with the records whose pins it read, for
/// `embodiment.pin-stale`'s examined set.
pub fn detect_rebaselines_examined(
    records: &[Record],
    config: &Config,
    read: &dyn Fn(&crate::locator::Locator) -> PinRead,
) -> (Population, Vec<Rebaseline>, Vec<FailedPin>, Vec<PathBuf>) {
    let mut found = Vec::new();
    let mut failed = Vec::new();
    let (population, examined) = crate::report::census_records(
        PopulationUnit::Record,
        records.iter().collect(),
        |record| record.path.clone(),
        |record| {
            // A type with no header has no evidence field to hold a pin (`ADR-50`).
            if let Some(t) = config
                .record_types
                .get(&record.record_type)
                .filter(|t| t.has_no_header())
            {
                return t.header_out_of_scope();
            }
            let locator_field =
                relation_field_name(config, &record.record_type, RelationRole::EmbodimentLocator);
            // `Realized-by` plus the Done-means item clauses (`ADR-96`): a pin in an
            // item clause is re-pinned as one in the header is.
            let Some(value) = evidence_text(record, locator_field) else {
                return Outcome::Absent;
            };
            let pins = stale_pins(record, &value, &config.embodiment, read, &mut failed);
            if !pins.is_empty() {
                let item_lines = stale_item_lines(record, &pins);
                found.push(Rebaseline {
                    item_lines,
                    items_section: crate::rules::items_section(config, &record.record_type),
                    creates_revision_log: false,
                    record: record.path.clone(),
                    field: locator_field.to_string(),
                    line: field_line(record, locator_field),
                    pins,
                });
            }
            Outcome::Examined
        },
    );
    (population, found, failed, examined)
}

/// The pins of `value`'s locators whose content changed, in order; a pin that
/// cannot be re-pinned is added to `failed` instead.
fn stale_pins(
    record: &Record,
    value: &str,
    embodiment: &crate::embodiment_model::EmbodimentDecl,
    read: &dyn Fn(&crate::locator::Locator) -> PinRead,
    failed: &mut Vec<FailedPin>,
) -> Vec<PinDrift> {
    let mut pins: Vec<PinDrift> = Vec::new();
    for entry in crate::locator::realized_by_evidence(value, embodiment) {
        let Ok(locator) = entry.parsed else { continue };
        let Some(crate::locator::Anchor::Pin(recorded)) = locator.anchor.clone() else {
            continue;
        };
        let mut fail = |reason: String| {
            note_failed_pin(failed, &record.path, locator.display(), reason);
        };
        match read(&locator) {
            // A scoped pin on a file that cannot be read cannot be
            // re-pinned either: list it rather than skip it silently.
            PinRead::Unreadable if locator.scope.is_some() => {
                fail(format!("file not found or unreadable: {}", locator.path));
            }
            PinRead::Unreadable => {}
            PinRead::Failed(reason) => fail(reason),
            PinRead::Current { hash, span, files } => {
                if hash != recorded
                    && !pins
                        .iter()
                        .any(|p| p.spelling == locator.spelling && p.recorded_hash == recorded)
                {
                    pins.push(PinDrift {
                        locator: locator.display(),
                        recorded_hash: recorded,
                        current_hash: hash,
                        span,
                        files,
                        spelling: locator.spelling.clone(),
                    });
                }
            }
        }
    }
    pins
}

/// The lines of the Done-means item clauses a stale pin sits on.
fn stale_item_lines(record: &Record, pins: &[PinDrift]) -> Vec<usize> {
    record
        .items
        .iter()
        .flat_map(|i| i.items.iter())
        .filter_map(|i| i.evidence.as_ref())
        .filter(|c| c.valid)
        .filter(|c| {
            pins.iter().any(|p| {
                c.text
                    .contains(&format!("{}@sha256:{}", p.spelling, p.recorded_hash))
            })
        })
        .map(|c| c.line)
        .collect()
}

/// Lists a pin that could not be read once per record and locator.
fn note_failed_pin(failed: &mut Vec<FailedPin>, record: &Path, locator: String, reason: String) {
    if !failed
        .iter()
        .any(|f: &FailedPin| f.record == record && f.locator == locator)
    {
        failed.push(FailedPin {
            record: record.to_path_buf(),
            locator,
            reason,
        });
    }
}

/// `line` with every whole-token occurrence of `old` (`spelling@sha256:hash`)
/// replaced by `new`, or `None` when there is none. A match must start at a
/// token boundary, so the pin on `a.rs` does not rewrite the pin on `lib/a.rs`
/// that carries the same hash, and must not run into a longer hash.
pub(crate) fn replace_exact_pin(line: &str, old: &str, new: &str) -> Option<String> {
    let path_char = |c: char| c.is_alphanumeric() || "_./-~@+%".contains(c);
    let mut out = String::with_capacity(line.len());
    let mut rest = 0;
    let mut found = false;
    for (at, _) in line.match_indices(old) {
        if at < rest {
            continue;
        }
        let before_ok = line[..at].chars().next_back().is_none_or(|c| !path_char(c));
        let after_ok = line[at + old.len()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_hexdigit());
        if before_ok && after_ok {
            out.push_str(&line[rest..at]);
            out.push_str(new);
            rest = at + old.len();
            found = true;
        }
    }
    out.push_str(&line[rest..]);
    found.then_some(out)
}

/// What starts the row `apply_rebaseline` writes; `rebaseline_row_pins` parses it.
pub const REBASELINE_ROW_PREFIX: &str = "Re-baselined (attested by ";

/// One re-pin a tool-written row names: the locator, the hash text it moved
/// from (each side, for a merge row) and the hash text it moved to, as written
/// (the tool's 12-character prefix, or the full hash).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowPin {
    pub locator: String,
    pub from: Vec<String>,
    pub to: String,
}

/// The re-pins a re-baseline row names, or `None` when `row` is not one:
/// the list between `re-pinned ` and `. Reason: `, each item `` `locator`
/// [(lines a-b)] old -> new ``.
pub fn rebaseline_row_pins(row: &str) -> Option<Vec<RowPin>> {
    let rest = &row[row.find(REBASELINE_ROW_PREFIX)?..];
    let list = rest
        .split_once("): re-pinned ")?
        .1
        .split_once(". Reason: ")?
        .0;
    list.split(", `")
        .map(|item| {
            let (locator, tail) = item.trim_start_matches('`').split_once('`')?;
            let tail = tail.trim();
            let tail = match tail.strip_prefix("(lines ") {
                Some(t) => t.split_once(')')?.1.trim(),
                None => tail,
            };
            let (from, to) = tail.split_once(" -> ")?;
            Some(RowPin {
                locator: locator.to_string(),
                from: vec![from.trim().to_string()],
                to: to.trim().to_string(),
            })
        })
        .collect()
}

// Implements: ADR-67 (attributed re-baselining of a pin)
/// New file content for re-pinning one record: each stale pin on the
/// `Realized-by` line becomes the current hash and nothing else on the line
/// moves, then one revision-log row names who attested and why. Pure. Fails
/// when a pin is no longer on the line (a concurrent edit since detect) or the
/// record has no revision log to record the attestation in.
pub fn apply_rebaseline(
    content: &str,
    rebaseline: &Rebaseline,
    today: &str,
    attestation: &Attestation,
    reason: &str,
    log_id: &crate::config::RevisionLogId,
    shape: &crate::config::RevisionLogShape,
) -> Result<String, String> {
    let mut doc = LineDoc::parse(content);
    let lines = evidence_edit_lines(
        &doc,
        &rebaseline.field,
        rebaseline.line,
        &rebaseline.item_lines,
        "detect ran",
    )?;
    for pin in &rebaseline.pins {
        let old = format!("{}@sha256:{}", pin.spelling, pin.recorded_hash);
        let new = format!("{}@sha256:{}", pin.spelling, pin.current_hash);
        let mut replaced_anywhere = false;
        for &at in &lines {
            let line = doc.line(at).unwrap_or_default().to_string();
            if let Some(replaced) = replace_exact_pin(&line, &old, &new) {
                doc.replace_line(at, replaced);
                replaced_anywhere = true;
            }
        }
        if !replaced_anywhere {
            return Err(format!(
                "the pin on '{}' is no longer on the '{}' line or in a {} item clause -- the record may have changed since detect ran",
                pin.locator, rebaseline.field, rebaseline.items_section
            ));
        }
    }

    let moved = rebaseline
        .pins
        .iter()
        .map(|p| {
            let lines = p
                .span
                .as_ref()
                .map(|s| format!(" (lines {}-{})", s.start, s.end))
                .unwrap_or_default();
            format!(
                "`{}`{lines} {} -> {}",
                p.locator,
                short(&p.recorded_hash),
                short(&p.current_hash)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let narrative = format!(
        "{REBASELINE_ROW_PREFIX}{}): re-pinned {moved}. Reason: {reason} **Why:** {}",
        attestation.label(),
        attestation.rebaseline_why()
    );
    append_log_rows(
        &mut doc,
        log_id,
        &shape.for_evidence(),
        today,
        &[narrative],
        "re-baseline",
    )?;
    Ok(doc.to_string())
}

/// The 1-based lines a pin edit may land on: the evidence field's line when the
/// record has one (or has no item clauses to hold the evidence instead), then
/// the Done-means item clause lines (`ADR-96`). `changed_since` finishes the
/// "record may have changed since ..." refusal. Shared by `apply_rebaseline`
/// and `reverify::apply_reverify`.
pub(crate) fn evidence_edit_lines(
    doc: &LineDoc,
    field: &str,
    field_line: usize,
    item_lines: &[usize],
    changed_since: &str,
) -> Result<Vec<usize>, String> {
    let mut lines: Vec<usize> = Vec::new();
    if field_line != 0 || item_lines.is_empty() {
        let key = format!("{field}:");
        let at = doc
            .find_line(|l| l.trim_start().starts_with(&key))
            .ok_or_else(|| {
                format!(
                    "could not find the '{field}' line to edit -- the record may have changed since {changed_since}"
                )
            })?;
        lines.push(at);
    }
    lines.extend(item_lines);
    Ok(lines)
}

/// Why `content` has no revision log a tool row can be appended to, or `None`
/// when it has one. `verb` finishes "refusing to ... without one to record the
/// attestation in". `urzua reverify`'s detect asks this too, so it never offers
/// a write that `--apply` would refuse.
pub fn revision_log_refusal(
    content: &str,
    log_id: &crate::config::RevisionLogId,
    shape: &crate::config::RevisionLogShape,
    verb: &str,
) -> Option<String> {
    locate_revision_log(content, log_id, shape, verb).err()
}

fn locate_revision_log(
    content: &str,
    log_id: &crate::config::RevisionLogId,
    shape: &crate::config::RevisionLogShape,
    verb: &str,
) -> Result<crate::rules::RevisionLog, String> {
    let log = find_revision_log_entries(content, log_id, shape).ok_or_else(|| {
        format!("record has no Revision log section -- refusing to {verb} without one to record the attestation in")
    })?;
    let log = log.map_err(|problem| problem.message)?;
    if log.append_after().is_none() {
        return Err(NO_LOG_TABLE.to_string());
    }
    Ok(log)
}

/// `content` with one tool-authored row appended to its revision log, in the
/// log's own layout. Fails, changing nothing, as [`append_log_rows`] does.
pub fn append_revision_row(
    content: &str,
    log_id: &crate::config::RevisionLogId,
    shape: &crate::config::RevisionLogShape,
    today: &str,
    narrative: &str,
) -> Result<String, String> {
    let mut doc = LineDoc::parse(content);
    append_log_rows(
        &mut doc,
        log_id,
        shape,
        today,
        &[narrative.to_string()],
        "record the approval",
    )?;
    Ok(doc.to_string())
}

/// Appends one tool-authored row per narrative after the revision log's last
/// row, in the log's own layout. Fails, changing nothing, when the log is
/// missing, unreadable or has no row to append after.
pub(crate) fn append_log_rows(
    doc: &mut LineDoc,
    log_id: &crate::config::RevisionLogId,
    shape: &crate::config::RevisionLogShape,
    today: &str,
    narratives: &[String],
    verb: &str,
) -> Result<(), String> {
    let log = locate_revision_log(&doc.to_string(), log_id, shape, verb)?;
    let last_line = log.append_after().unwrap_or_default();
    let prefix = doc
        .line(last_line)
        .and_then(table_row_prefix)
        .unwrap_or("> ")
        .to_string();
    let mut rows = Vec::new();
    for narrative in narratives {
        rows.push(log_row(&prefix, log.layout, shape, today, narrative)?);
    }
    let mut after = last_line;
    for row in rows {
        doc.insert_after(after, row);
        after += 1;
    }
    Ok(())
}

/// A tool-authored revision-log row, laid out by the log's own header
/// (`ADR-94`): the date in the date column, the type's `tool_class` in the
/// class column, the narrative in the first remaining column, any other cell
/// empty. A log with no such column left is refused, as one with no rows to
/// append after is.
pub(crate) fn log_row(
    prefix: &str,
    layout: crate::rules::LogLayout,
    shape: &crate::config::RevisionLogShape,
    today: &str,
    narrative: &str,
) -> Result<String, String> {
    if layout.date == layout.class {
        return Err(
            "record's Revision log has its date and class in the same column -- refusing to write a row there".to_string(),
        );
    }
    let Some(narrative_at) = (0..layout.width).find(|i| *i != layout.date && *i != layout.class)
    else {
        return Err(
            "record's Revision log table has no column left for the narrative besides the date and class columns -- refusing to write a row there".to_string(),
        );
    };
    let mut cells = vec![String::new(); layout.width];
    cells[layout.date] = today.to_string();
    cells[layout.class] = format!("**{}**", shape.tool_class);
    cells[narrative_at] = narrative.replace('|', "\\|");
    Ok(format!("{prefix}| {} |", cells.join(" | ")))
}

fn short(hash: &str) -> &str {
    hash.get(..12).unwrap_or(hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn a_value_written_into_quotes_reads_back_as_itself() {
        for (line, value) in [
            ("Status: 'Planned'", "It's done"),
            ("Status: \"Planned\"", "say \"x\""),
            ("Status: \"Planned\"", r"a\b"),
            ("Status: 'Planned'", r"a\b"),
        ] {
            let written = replace_field_value(line, "Status", "Planned", value).unwrap();
            let read: std::collections::BTreeMap<String, String> =
                yaml_serde::from_str(&written).unwrap();
            assert_eq!(read["Status"], value, "{written}");
        }
    }

    #[test]
    fn a_pipe_in_the_narrative_is_escaped_so_it_stays_one_cell() {
        let layout = crate::rules::LogLayout {
            width: 3,
            date: 0,
            class: 2,
        };
        let row = log_row(
            "",
            layout,
            &crate::config::RevisionLogShape::default(),
            "2026-11-09",
            "Pinned a|b.rs",
        )
        .unwrap();
        assert!(row.contains("Pinned a\\|b.rs"), "{row}");
        assert_eq!(row.matches(" | ").count(), 2, "{row}");
    }

    /// `detect_repairs` over a tree in which every file a record cites exists
    /// and is tracked, no blocked record and the given back-pointers.
    fn detect(
        records: &[Record],
        config: &Config,
        drifted: &HashSet<PathBuf>,
        fresh: &HashSet<PathBuf>,
        back_pointed: &crate::rules::BackPointerEvidence,
    ) -> (Population, Vec<Repair>) {
        let tracked: Vec<PathBuf> = records
            .iter()
            .filter_map(|r| r.header.get("Realized-by"))
            .flat_map(|v| crate::rules::realized_by_locator_paths(v, &config.embodiment))
            .map(PathBuf::from)
            .collect();
        let present = |_: &str| true;
        let untracked = |_: &str| false;
        let env = crate::rules::LocatorEnv {
            config,
            opts: config.rule_opts(crate::rules::RULE_EMBODIMENT_LOCATOR_EXISTS),
            tracked: &tracked,
            present: &present,
            read: &crate::locator::no_file_text,
            untracked_on_disk: &untracked,
            tree: crate::rules::WORKING_TREE,
            records: &[],
        };
        let blocked = std::collections::HashMap::new();
        let ctx = DeliveryContext {
            back_pointed,
            env: &env,
            blocked: &blocked,
        };
        detect_repairs(records, config, drifted, fresh, &ctx)
    }

    fn record(path: &str, content: &str) -> Record {
        Record::parse(PathBuf::from(path), "adr".to_string(), content)
    }

    fn attest(name: &str) -> Attestation {
        Attestation::new(name, IdentitySource::GhVerified, ActorKind::Unspecified)
    }

    /// `ADR-89` section 5 pins the row text: the identity source and the actor
    /// kind follow the name, in both tool-authored row kinds.
    #[test]
    fn the_attestation_label_names_the_source_and_the_actor_kind() {
        let verified = Attestation::new("ana", IdentitySource::GhVerified, ActorKind::Agent);
        assert_eq!(verified.label(), "ana, identity: gh-verified, actor: agent");
        let git = Attestation::new("ana", IdentitySource::GitConfig, ActorKind::Human);
        assert_eq!(git.label(), "ana, identity: git-config, actor: human");
        let mut asserted =
            Attestation::new("ana", IdentitySource::Asserted, ActorKind::Unspecified);
        assert_eq!(
            asserted.label(),
            "ana, identity: asserted, actor: unspecified"
        );
        asserted.verified_login = Some("octo".to_string());
        assert_eq!(
            asserted.label(),
            "ana, identity: asserted, actor: unspecified, verified login: octo"
        );
    }

    #[test]
    fn a_rebaseline_row_says_who_re_verified_by_actor_kind() {
        let content = "---\nEmbodiment: Implemented\nRealized-by: 'code:src/a.rs@sha256:aaaaaaaaaaaaaaaaaaaaaaaa'\n---\n# 1\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n";
        let rb = || Rebaseline {
            item_lines: Vec::new(),
            items_section: String::new(),
            creates_revision_log: false,
            record: PathBuf::from("docs/adr/ADR-1-a.md"),
            field: "Realized-by".to_string(),
            line: 3,
            pins: vec![PinDrift {
                locator: "code:src/a.rs".to_string(),
                recorded_hash: "aaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
                current_hash: "bbbbbbbbbbbbbbbbbbbbbbbb".to_string(),
                span: None,
                files: Vec::new(),
                spelling: "code:src/a.rs".to_string(),
            }],
        };
        for (actor, wording) in [
            (ActorKind::Agent, "an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR."),
            (ActorKind::Human, "a person re-verified that the claim still holds."),
            (ActorKind::Unspecified, "the attesting actor re-verified that the claim still holds."),
        ] {
            let who = Attestation::new("ana", IdentitySource::Asserted, actor);
            let out = apply_rebaseline(content, &rb(), "2026-11-06", &who, "Reason.", &Default::default(), &Default::default()).unwrap();
            let row = out.lines().find(|l| l.contains("Re-baselined")).unwrap();
            assert!(row.contains(&format!("**Why:** the pinned evidence changed and {wording} |")), "{row}");
            assert!(!row.contains("a reviewer re-verified"), "{row}");
            assert_eq!(row.matches('|').count(), 4, "{row}");
        }
    }

    #[test]
    fn a_rebaseline_row_carries_the_source_and_the_actor_kind() {
        let content = "---\nEmbodiment: Implemented\nRealized-by: 'code:src/a.rs@sha256:aaaaaaaaaaaaaaaaaaaaaaaa'\n---\n# 1\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n";
        let rb = Rebaseline {
            item_lines: Vec::new(),
            items_section: String::new(),
            creates_revision_log: false,
            record: PathBuf::from("docs/adr/ADR-1-a.md"),
            field: "Realized-by".to_string(),
            line: 3,
            pins: vec![PinDrift {
                locator: "code:src/a.rs".to_string(),
                recorded_hash: "aaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
                current_hash: "bbbbbbbbbbbbbbbbbbbbbbbb".to_string(),
                span: None,
                files: Vec::new(),
                spelling: "code:src/a.rs".to_string(),
            }],
        };
        let who = Attestation::new("ana", IdentitySource::Asserted, ActorKind::Agent);
        let out = apply_rebaseline(
            content,
            &rb,
            "2026-11-06",
            &who,
            "Reason.",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        assert!(
            out.contains(
                "| 2026-11-06 | Re-baselined (attested by ana, identity: asserted, actor: agent): re-pinned "
            ),
            "{out}"
        );
        // The existing row is untouched.
        assert!(out.contains("| 2026-01-01 | Initial. | **structural** |"));
    }

    #[test]
    fn a_rebaseline_rewrites_the_exact_pin_and_not_one_whose_spelling_ends_with_it() {
        let h = "aaaaaaaaaaaaaaaaaaaaaaaa";
        let content = format!("---\nRealized-by: 'lib/a.rs@sha256:{h}, a.rs@sha256:{h}'\n---\n# 1\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n");
        let rb = Rebaseline {
            item_lines: Vec::new(),
            items_section: String::new(),
            creates_revision_log: false,
            record: PathBuf::from("docs/adr/ADR-1-a.md"),
            field: "Realized-by".to_string(),
            line: 2,
            pins: vec![PinDrift {
                locator: "a.rs".to_string(),
                recorded_hash: h.to_string(),
                current_hash: "bbbbbbbbbbbbbbbbbbbbbbbb".to_string(),
                span: None,
                files: Vec::new(),
                spelling: "a.rs".to_string(),
            }],
        };
        let who = Attestation::new("ana", IdentitySource::Asserted, ActorKind::Agent);
        let out = apply_rebaseline(
            &content,
            &rb,
            "2026-11-06",
            &who,
            "R.",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        assert!(
            out.contains(&format!(
                "lib/a.rs@sha256:{h}, a.rs@sha256:bbbbbbbbbbbbbbbbbbbbbbbb"
            )),
            "{out}"
        );
    }

    #[test]
    fn a_rebaseline_refusal_names_the_declared_item_section() {
        let h = "aaaaaaaaaaaaaaaaaaaaaaaa";
        let content = "---\nRealized-by: 'src/b.rs'\n---\n# 1\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n";
        let rb = Rebaseline {
            item_lines: Vec::new(),
            items_section: "Done when".to_string(),
            creates_revision_log: false,
            record: PathBuf::from("docs/adr/ADR-1-a.md"),
            field: "Realized-by".to_string(),
            line: 2,
            pins: vec![PinDrift {
                locator: "a.rs".to_string(),
                recorded_hash: h.to_string(),
                current_hash: "bbbbbbbbbbbbbbbbbbbbbbbb".to_string(),
                span: None,
                files: Vec::new(),
                spelling: "a.rs".to_string(),
            }],
        };
        let who = Attestation::new("ana", IdentitySource::Asserted, ActorKind::Agent);
        let err = apply_rebaseline(
            content,
            &rb,
            "2026-11-06",
            &who,
            "R.",
            &Default::default(),
            &Default::default(),
        )
        .unwrap_err();
        assert!(err.contains("in a Done when item clause"), "{err}");
        assert!(!err.contains("Done means"), "{err}");
    }

    fn no_relation_field_overrides() -> Config {
        Config {
            schema_version: crate::config::CURRENT_SCHEMA_VERSION,
            roadmap: Default::default(),
            relation_pairs: Vec::new(),
            fail_on: Default::default(),
            embodiment: Default::default(),
            locator_resolvers: Default::default(),
            upgraded_from: None,
            pointer_targets: Default::default(),
            part_of: Default::default(),
            export: Default::default(),
            declared_status_entries: Default::default(),
            override_log: None,
            block_on: None,
            attestation: Default::default(),
            new: Default::default(),
            waive: Default::default(),
            migrate: Default::default(),
            discovery: Default::default(),
            harness: None,
            authority: None,
            hooks: Default::default(),
            rules: std::collections::BTreeMap::new(),
            record_types: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn a_sticky_state_is_never_repaired_and_a_neighbour_still_is() {
        let mut config = no_relation_field_overrides();
        config.rules.insert(
            crate::rules::RULE_EMBODIMENT_CONSISTENCY.to_string(),
            yaml_serde::from_str("{level: warn, sticky_states: [Deprecated]}").unwrap(),
        );
        let sticky = record(
            "docs/adr/0001-x.md",
            "---\nEmbodiment: Deprecated\nRealized-by: spec:docs/x.md\n---\n",
        );
        let neighbour = record(
            "docs/adr/0002-y.md",
            "---\nEmbodiment: Verified\nRealized-by: spec:docs/x.md\n---\n",
        );
        let (population, repairs) = detect(
            &[sticky, neighbour],
            &config,
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
        );
        assert_eq!(population.examined(), 2);
        assert_eq!(repairs.len(), 1);
        assert!(repairs[0].record.ends_with("0002-y.md"));
    }

    #[test]
    fn a_back_pointed_record_repairs_to_implemented_not_specified_observed_failing() {
        let r = record(
            "docs/adr/0001-x.md",
            "---\nEmbodiment: Specified\nRealized-by: spec:docs/x.md\n---\n",
        );
        let cited: HashSet<PathBuf> = [PathBuf::from("docs/adr/0001-x.md")].into();
        let (_, repairs) = detect(
            &[r],
            &no_relation_field_overrides(),
            &HashSet::new(),
            &HashSet::new(),
            &crate::rules::BackPointerEvidence {
                code: cited.clone(),
                ..Default::default()
            },
        );
        assert_eq!(repairs.len(), 1);
        assert_eq!(repairs[0].computed_value, "Implemented");
    }

    #[test]
    fn a_mismatched_embodiment_is_a_tier_1_repair_observed_failing() {
        let r = record(
            "docs/adr/0001-x.md",
            "---\nEmbodiment: Not started\nRealized-by: code:src/lib.rs\n---\n",
        );
        let (population, repairs) = detect(
            &[r],
            &no_relation_field_overrides(),
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
        );
        assert_eq!((population.eligible(), population.examined()), (1, 1));
        assert_eq!(repairs.len(), 1);
        assert_eq!(repairs[0].field, "Embodiment");
        assert_eq!(repairs[0].current_value, "Not started");
        assert_eq!(repairs[0].computed_value, "Implemented");
        assert_eq!(repairs[0].tier, 1);
    }

    #[test]
    fn a_drifted_record_is_repaired_to_drift_detected_observed_failing() {
        let r = record(
            "docs/adr/0001-x.md",
            "---\nEmbodiment: Implemented\nRealized-by: code:src/lib.rs\n---\n",
        );
        let drifted: HashSet<PathBuf> = [PathBuf::from("docs/adr/0001-x.md")].into();
        let (_, repairs) = detect(
            &[r],
            &no_relation_field_overrides(),
            &drifted,
            &HashSet::new(),
            &Default::default(),
        );
        assert_eq!(repairs.len(), 1);
        assert_eq!(repairs[0].computed_value, "Drift detected");
    }

    #[test]
    fn a_matching_embodiment_is_not_a_repair() {
        let r = record(
            "docs/adr/0001-x.md",
            "---\nEmbodiment: Implemented\nRealized-by: code:src/lib.rs\n---\n",
        );
        let (population, repairs) = detect(
            &[r],
            &no_relation_field_overrides(),
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
        );
        assert_eq!((population.eligible(), population.examined()), (1, 1));
        assert!(repairs.is_empty());
    }

    #[test]
    fn a_type_declaring_custom_embodiment_field_names_is_repaired_by_those_names_observed_failing()
    {
        let r = record(
            "docs/adr/0001-x.md",
            "---\nPhase: Not started\nEvidence: code:src/lib.rs\n---\n",
        );
        let config = Config {
            schema_version: crate::config::CURRENT_SCHEMA_VERSION,
            roadmap: Default::default(),
            relation_pairs: Vec::new(),
            fail_on: Default::default(),
            embodiment: Default::default(),
            locator_resolvers: Default::default(),
            upgraded_from: None,
            pointer_targets: Default::default(),
            part_of: Default::default(),
            export: Default::default(),
            declared_status_entries: Default::default(),
            override_log: None,
            block_on: None,
            attestation: Default::default(),
            new: Default::default(),
            waive: Default::default(),
            migrate: Default::default(),
            discovery: Default::default(),
            harness: None,
            authority: None,
            hooks: Default::default(),
            rules: std::collections::BTreeMap::new(),
            record_types: [(
                "adr".to_string(),
                crate::config::RecordTypeConfig {
                    exclude_files: Vec::new(),
                    dir: "docs/adr".to_string(),
                    extra_dirs: Vec::new(),
                    recursive: false,
                    layout: Default::default(),
                    entry: None,
                    identity: None,
                    fields: None,
                    sections: None,
                    statuses: None,
                    required_fields: vec![],
                    header_shape: crate::header::HeaderShape::default(),
                    prefix: None,
                    known_fields: Some(vec!["Phase".to_string(), "Evidence".to_string()]),
                    pointer_fields: None,
                    narrative_fields: None,
                    field_values: None,
                    field_formats: None,
                    schedule: None,
                    spec: None,
                    companion_fields: None,
                    relation_fields: Some(crate::config::RelationFields {
                        embodiment_state: Some("Phase".to_string()),
                        embodiment_locator: Some("Evidence".to_string()),
                        ..Default::default()
                    }),
                    revision_log: None,
                    role: None,
                    effective_requires: None,
                    permanent: None,
                    rejected_values: None,
                    waiver_fields: None,
                },
            )]
            .into_iter()
            .collect(),
        };
        let (population, repairs) = detect(
            &[r],
            &config,
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
        );
        assert_eq!((population.eligible(), population.examined()), (1, 1));
        assert_eq!(repairs.len(), 1, "{repairs:?}");
        assert_eq!(repairs[0].field, "Phase");
        assert_eq!(repairs[0].computed_value, "Implemented");
    }

    #[test]
    fn no_realized_by_leaves_the_record_eligible_but_unexamined() {
        // Absent, not out of population: the record was handed to this
        // function and reached no verdict, which is what `eligible() > 0`
        // says and a bare examined-count could not.
        let r = record("docs/adr/0001-x.md", "---\nEmbodiment: Not started\n---\n");
        let (population, repairs) = detect(
            &[r],
            &no_relation_field_overrides(),
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
        );
        assert_eq!((population.eligible(), population.examined()), (1, 0));
        assert!(repairs.is_empty());
    }

    fn sample_repair() -> Repair {
        Repair {
            record: PathBuf::from("docs/adr/0001-x.md"),
            field: "Embodiment".to_string(),
            line: 2,
            current_value: "Not started".to_string(),
            computed_value: "Verified".to_string(),
            tier: 1,
            evidence: "Realized-by: code:src/lib.rs, test:tests/it.rs".to_string(),
            inverse: None,
        }
    }

    #[test]
    fn apply_repair_edits_the_field_and_appends_a_revision_log_row_observed_failing() {
        let content = "---\nEmbodiment: Not started\n---\n# 0001 — X\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-08-20 | Initial. | **structural** |\n";
        let result = apply_repair(
            content,
            &sample_repair(),
            "2026-09-05",
            &attest("beau"),
            &Default::default(),
            &Default::default(),
            true,
        )
        .unwrap();
        assert!(result.contains("Embodiment: Verified"));
        assert!(!result.contains("Embodiment: Not started"));
        assert!(result.contains(
            "Tool-authored (by beau, identity: gh-verified, actor: unspecified): recomputed"
        ));
        assert!(result.contains("**structural**"));
        // the original row survives untouched
        assert!(result.contains("| 2026-08-20 | Initial. | **structural** |"));
    }

    fn empty_value_repair() -> Repair {
        Repair {
            current_value: String::new(),
            computed_value: "Implemented".to_string(),
            ..sample_repair()
        }
    }

    #[test]
    fn apply_repair_fills_a_null_tilde_or_empty_value_by_position_observed_failing() {
        for raw in ["null", "~", "", "Null", "NULL"] {
            let content = format!(
                "---\nEmbodiment: {raw}\nRealized-by: code:src/lib.rs\n---\n# 0001 — X\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-08-20 | Initial. | **structural** |\n"
            );
            let result = apply_repair(
                &content,
                &empty_value_repair(),
                "2026-09-05",
                &attest("beau"),
                &Default::default(),
                &Default::default(),
                true,
            )
            .unwrap();
            assert!(
                result.contains("\nEmbodiment: Implemented\n"),
                "{raw:?}: {result}"
            );
            assert!(!result.contains("ImplementedEmbodiment"), "{raw:?}");
            assert!(result.contains("stated no value disagreed"), "{raw:?}");
            assert!(!result.contains("stated `` disagreed"), "{raw:?}");
        }
    }

    #[test]
    fn apply_repair_does_not_touch_a_substring_of_the_field_name_or_prose_observed_failing() {
        // The stated value "Done" also occurs inside "Done-when:" and prose; only the
        // value after `Status:` may change.
        let repair = Repair {
            field: "Status".to_string(),
            current_value: "Done".to_string(),
            computed_value: "Planned".to_string(),
            ..sample_repair()
        };
        let content = "---\nDone-when: Done\nStatus: Done\n---\n# Done\n";
        let result = apply_repair(
            content,
            &repair,
            "2026-09-05",
            &attest("beau"),
            &Default::default(),
            &Default::default(),
            false,
        )
        .unwrap();
        assert_eq!(
            result,
            "---\nDone-when: Done\nStatus: Planned\n---\n# Done\n"
        );
    }

    #[test]
    fn apply_repair_refuses_an_empty_stated_value_when_the_field_now_has_one() {
        let content = "---\nEmbodiment: Verified\n---\n# 0001 — X\n";
        let err = apply_repair(
            content,
            &empty_value_repair(),
            "2026-09-05",
            &attest("beau"),
            &Default::default(),
            &Default::default(),
            false,
        )
        .unwrap_err();
        assert!(err.contains("could not find"), "{err}");
    }

    #[test]
    fn apply_repair_refuses_without_a_revision_log_section() {
        let content = "---\nEmbodiment: Not started\n---\n# 0001 — X\n";
        let err = apply_repair(
            content,
            &sample_repair(),
            "2026-09-05",
            &attest("beau"),
            &Default::default(),
            &Default::default(),
            true,
        )
        .unwrap_err();
        assert!(err.contains("Revision log"));
    }

    #[test]
    fn apply_repair_without_a_required_log_edits_only_the_field() {
        let content = "---\nEmbodiment: Not started\n---\n# 0001 — X\n";
        let result = apply_repair(
            content,
            &sample_repair(),
            "2026-09-05",
            &attest("beau"),
            &Default::default(),
            &Default::default(),
            false,
        )
        .unwrap();
        assert_eq!(result, "---\nEmbodiment: Verified\n---\n# 0001 — X\n");
    }

    #[test]
    fn apply_repair_refuses_when_the_stated_value_has_already_changed() {
        // The record changed since detect ran (e.g. a concurrent edit) --
        // RFC-0008 §4's re-verify-before-write requirement, exercised at the
        // level this pure function can enforce: it can't find what it was
        // told to replace.
        let content = "---\nEmbodiment: Implemented\n---\n# 0001 — X\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-08-20 | Initial. | **structural** |\n";
        let err = apply_repair(
            content,
            &sample_repair(),
            "2026-09-05",
            &attest("beau"),
            &Default::default(),
            &Default::default(),
            true,
        )
        .unwrap_err();
        assert!(err.contains("could not find"));
    }

    #[test]
    fn apply_repair_appends_a_plain_table_row_inside_the_plain_table_observed_failing() {
        let content = "---\nEmbodiment: Not started\n---\n# 0001 — X\n\n**Revision log**\n\n| Date | Change | Class |\n|---|---|---|\n| 2026-08-20 | Initial. | **structural** |\n";
        let result = apply_repair(
            content,
            &sample_repair(),
            "2026-09-05",
            &attest("beau"),
            &Default::default(),
            &Default::default(),
            true,
        )
        .unwrap();
        let last = result.lines().last().unwrap();
        assert!(last.starts_with("| 2026-09-05 |"), "{last}");
        assert!(!result.contains("> | 2026-09-05"));
    }

    #[test]
    fn apply_repair_on_a_crlf_file_changes_only_the_intended_lines_observed_failing() {
        let content = "# 0001 — X\r\n\r\n> Embodiment: Not started\r\n\r\n> **Revision log**\r\n>\r\n> | Date | Change | Class |\r\n> |---|---|---|\r\n> | 2026-08-20 | Initial. | **structural** |";
        let result = apply_repair(
            content,
            &sample_repair(),
            "2026-09-05",
            &attest("beau"),
            &Default::default(),
            &Default::default(),
            true,
        )
        .unwrap();
        assert!(result.starts_with(
            "# 0001 — X\r\n\r\n> Embodiment: Verified\r\n\r\n> **Revision log**\r\n>\r\n"
        ));
        assert!(!result.replace("\r\n", "").contains('\n'), "bare LF");
        assert!(!result.ends_with('\n'), "trailing newline was added");
        assert_eq!(result.lines().count(), content.lines().count() + 1);
    }

    #[test]
    fn fresh_drift_leaves_a_stated_drift_detected_alone_observed_failing() {
        let r = record(
            "docs/adr/0001-x.md",
            "---\nEmbodiment: Drift detected\nRealized-by: code:src/lib.rs\n---\n",
        );
        let fresh: HashSet<PathBuf> = [PathBuf::from("docs/adr/0001-x.md")].into();
        let (_, repairs) = detect(
            &[r],
            &no_relation_field_overrides(),
            &HashSet::new(),
            &fresh,
            &Default::default(),
        );
        assert!(repairs.is_empty(), "{repairs:?}");
    }

    const H1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const H2: &str = "2222222222222222222222222222222222222222222222222222222222222222";

    fn pinned(path: &str, hash: &str) -> Record {
        record(
            path,
            &format!(
                "---\nEmbodiment: Implemented\nRealized-by: 'spec:docs/s.md, code:src/a.rs@sha256:{hash}, test:t.rs'\n---\n# 1\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n"
            ),
        )
    }

    #[test]
    fn a_stale_pin_is_listed_with_both_hashes_and_a_current_one_is_not_observed_failing() {
        let stale = pinned("docs/adr/0001-x.md", H1);
        let current = pinned("docs/adr/0002-y.md", H2);
        let lookup = |l: &crate::locator::Locator| {
            if l.path == "src/a.rs" {
                PinRead::Current {
                    hash: H2.to_string(),
                    span: None,
                    files: Vec::new(),
                }
            } else {
                PinRead::Unreadable
            }
        };
        let (population, found, failed) =
            detect_rebaselines(&[stale, current], &no_relation_field_overrides(), &lookup);
        assert!(failed.is_empty());
        assert_eq!(population.examined(), 2);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pins[0].recorded_hash, H1);
        assert_eq!(found[0].pins[0].current_hash, H2);
    }

    #[test]
    fn re_pinning_moves_only_the_hash_and_logs_who_and_why_observed_failing() {
        let r = pinned("docs/adr/0001-x.md", H1);
        let lookup = |_: &crate::locator::Locator| PinRead::Current {
            hash: H2.to_string(),
            span: None,
            files: Vec::new(),
        };
        let (_, found, _) = detect_rebaselines(&[r], &no_relation_field_overrides(), &lookup);
        let content = format!(
            "---\nEmbodiment: Implemented\nRealized-by: 'spec:docs/s.md, code:src/a.rs@sha256:{H1}, test:t.rs'\n---\n# 1\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n"
        );
        let out = apply_rebaseline(
            &content,
            &found[0],
            "2026-11-04",
            &attest("ana"),
            "Read the diff; the claim holds.",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        assert!(out.contains(&format!(
            "Realized-by: 'spec:docs/s.md, code:src/a.rs@sha256:{H2}, test:t.rs'"
        )));
        assert!(out.contains("attested by ana"));
        assert!(out.contains("Read the diff; the claim holds."));
        // Applying the same rebaseline again finds no pin to move.
        assert!(apply_rebaseline(
            &out,
            &found[0],
            "d",
            &attest("ana"),
            "r",
            &Default::default(),
            &Default::default()
        )
        .is_err());
    }

    fn scoped(path: &str, spec: &str, hash: &str) -> Record {
        record(
            path,
            &format!(
                "---\nEmbodiment: Implemented\nRealized-by: 'code:src/a.rs{spec}@sha256:{hash}, code:src/b.rs#Gone@sha256:{hash}'\n---\n# 1\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n"
            ),
        )
    }

    #[test]
    fn a_scoped_pin_is_re_pinned_in_its_own_spelling_and_an_unresolving_one_is_a_failed_pin() {
        let r = scoped("docs/adr/0001-x.md", "#Foo::bar", H1);
        let lookup = |l: &crate::locator::Locator| match l.path.as_str() {
            "src/a.rs" => PinRead::Current {
                hash: H2.to_string(),
                span: Some(PinSpan {
                    start: 10,
                    end: 14,
                    text: "fn bar() {}".to_string(),
                }),
                files: Vec::new(),
            },
            _ => PinRead::Failed("'Gone' matches nothing".to_string()),
        };
        let (_, found, failed) = detect_rebaselines(
            std::slice::from_ref(&r),
            &no_relation_field_overrides(),
            &lookup,
        );
        // Per pin, not per record: the resolvable one is listed, the other fails.
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pins.len(), 1);
        assert_eq!(found[0].pins[0].locator, "src/a.rs#Foo::bar");
        assert_eq!(found[0].pins[0].span.as_ref().map(|s| s.start), Some(10));
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].locator, "src/b.rs#Gone");
        assert!(failed[0].reason.contains("matches nothing"));

        let content = format!(
            "---\nEmbodiment: Implemented\nRealized-by: 'code:src/a.rs#Foo::bar@sha256:{H1}, code:src/b.rs#Gone@sha256:{H1}'\n---\n# 1\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n"
        );
        let out = apply_rebaseline(
            &content,
            &found[0],
            "2026-11-04",
            &attest("ana"),
            "ok.",
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        assert!(out.contains(&format!(
            "code:src/a.rs#Foo::bar@sha256:{H2}, code:src/b.rs#Gone@sha256:{H1}"
        )));
        assert!(out.contains("(lines 10-14)"));
    }

    #[test]
    fn a_status_repair_edits_the_status_line_not_a_title_that_mentions_both_words() {
        let content = "---\nStatus: Planned\n---\n# Planned work whose Status is open\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-08-20 | Filed. | **structural** |\n";
        let repair = Repair {
            record: PathBuf::from("docs/milestones/MILE-1-x.md"),
            field: "Status".to_string(),
            line: 2,
            current_value: "Planned".to_string(),
            computed_value: "Done".to_string(),
            tier: 1,
            evidence: "Realized-by computes to Implemented".to_string(),
            inverse: None,
        };
        let result = apply_repair(
            content,
            &repair,
            "2026-11-04",
            &attest("beau"),
            &Default::default(),
            &Default::default(),
            true,
        )
        .unwrap();
        assert!(result.contains("\nStatus: Done\n"), "{result}");
        assert!(
            result.contains("# Planned work whose Status is open"),
            "{result}"
        );
        assert!(
            result.contains("disagreed with the computed value `Done`"),
            "{result}"
        );
    }

    // ---- ADR-94: the tool writes the type's tool_class, laid out by the log's header ----

    fn shape(
        classes: Option<&[&str]>,
        class_column: Option<&str>,
        date_column: Option<&str>,
        tool_class: &str,
    ) -> crate::config::RevisionLogShape {
        crate::config::RevisionLogShape {
            classes: classes.map_or_else(
                || crate::config::RevisionLogShape::default().classes,
                |c| c.iter().map(|c| c.to_string()).collect(),
            ),
            class_column: class_column.map(str::to_string),
            date_column: date_column.map(str::to_string),
            tool_class: tool_class.to_string(),
            evidence_class: tool_class.to_string(),
            narrative_column: "Change".to_string(),
        }
    }

    fn repair_with(
        content: &str,
        shape: &crate::config::RevisionLogShape,
    ) -> Result<String, String> {
        apply_repair(
            content,
            &sample_repair(),
            "2026-09-05",
            &attest("beau"),
            &Default::default(),
            shape,
            true,
        )
    }

    fn log_doc(header: &str, sep: &str, row: &str) -> String {
        format!(
            "---\nEmbodiment: Not started\n---\n# 0001 — X\n\n> **Revision log**\n>\n> {header}\n> {sep}\n> {row}\n"
        )
    }

    #[test]
    fn apply_repair_writes_the_declared_tool_class_not_a_literal() {
        let content = log_doc(
            "| Date | Change | Class |",
            "|---|---|---|",
            "| 2026-08-20 | Initial. | **minor** |",
        );
        let out = repair_with(
            &content,
            &shape(Some(&["major", "minor"]), None, None, "minor"),
        )
        .unwrap();
        let row = out.lines().find(|l| l.contains("Tool-authored")).unwrap();
        assert!(row.ends_with("| **minor** |"), "{row}");
        assert!(!out.contains("**structural**"), "{out}");
    }

    #[test]
    fn apply_repair_lays_the_row_out_by_the_declared_header() {
        let content = log_doc(
            "| Class | Date | Change |",
            "|---|---|---|",
            "| **major** | 2026-08-20 | Initial. |",
        );
        let out = repair_with(
            &content,
            &shape(
                Some(&["major", "structural"]),
                Some("Class"),
                Some("Date"),
                "major",
            ),
        )
        .unwrap();
        let row = out.lines().find(|l| l.contains("Tool-authored")).unwrap();
        assert!(
            row.starts_with("> | **major** | 2026-09-05 | Tool-authored"),
            "{row}"
        );
        assert!(row.ends_with(". |"), "{row}");
        assert_eq!(row.matches('|').count(), 4, "{row}");
    }

    #[test]
    fn apply_repair_leaves_other_columns_empty_and_puts_the_narrative_in_the_first_remaining() {
        let content = log_doc(
            "| Date | Change | Notes | Class |",
            "|---|---|---|---|",
            "| 2026-08-20 | Initial. | n | **structural** |",
        );
        let out = repair_with(&content, &Default::default()).unwrap();
        let row = out.lines().find(|l| l.contains("Tool-authored")).unwrap();
        assert!(row.starts_with("> | 2026-09-05 | Tool-authored"), "{row}");
        assert!(row.ends_with("|  | **structural** |"), "{row}");
        assert_eq!(row.matches('|').count(), 5, "{row}");
    }

    #[test]
    fn apply_repair_refuses_a_log_with_no_column_left_for_the_narrative() {
        let content = log_doc(
            "| Date | Class |",
            "|---|---|",
            "| 2026-08-20 | **structural** |",
        );
        let err = repair_with(&content, &Default::default()).unwrap_err();
        assert!(err.contains("narrative"), "{err}");
        // A date column that is the class column leaves none either.
        let content = log_doc(
            "| Date | Change | Class |",
            "|---|---|---|",
            "| 2026-08-20 | A. | **structural** |",
        );
        let err =
            repair_with(&content, &shape(None, Some("Date"), None, "structural")).unwrap_err();
        assert!(err.contains("narrative") || err.contains("same"), "{err}");
    }

    #[test]
    fn apply_repair_refuses_a_log_whose_declared_column_is_missing() {
        let content = log_doc(
            "| Date | Change | Kind |",
            "|---|---|---|",
            "| 2026-08-20 | A. | **structural** |",
        );
        let err =
            repair_with(&content, &shape(None, Some("Class"), None, "structural")).unwrap_err();
        assert!(err.contains("no column named"), "{err}");
        assert!(err.contains("Class"), "{err}");
    }

    #[test]
    fn apply_rebaseline_writes_the_declared_tool_class_laid_out_by_the_header() {
        let r = pinned("docs/adr/0001-x.md", H1);
        let lookup = |_: &crate::locator::Locator| PinRead::Current {
            hash: H2.to_string(),
            span: None,
            files: Vec::new(),
        };
        let (_, found, _) = detect_rebaselines(&[r], &no_relation_field_overrides(), &lookup);
        let content = format!(
            "---\nEmbodiment: Implemented\nRealized-by: 'spec:docs/s.md, code:src/a.rs@sha256:{H1}, test:t.rs'\n---\n# 1\n\n> **Revision log**\n>\n> | Class | Date | Change |\n> |---|---|---|\n> | **major** | 2026-01-01 | Initial. |\n"
        );
        let out = apply_rebaseline(
            &content,
            &found[0],
            "2026-11-04",
            &attest("ana"),
            "Read the diff.",
            &Default::default(),
            &shape(
                Some(&["major", "minor"]),
                Some("Class"),
                Some("Date"),
                "major",
            ),
        )
        .unwrap();
        let row = out.lines().find(|l| l.contains("Re-baselined")).unwrap();
        assert!(
            row.starts_with("> | **major** | 2026-11-04 | Re-baselined (attested by ana"),
            "{row}"
        );
        assert!(!out.contains("**structural**"), "{out}");
    }
}
