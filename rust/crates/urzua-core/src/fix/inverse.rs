//! The missing inverse of a declared relation (`MILE-287`): when record A
//! claims a relation with B and B does not name A back, the other half is
//! computable, so `urzua fix` lists it and `--apply` writes it on B.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{field_line, is_empty_yaml_value, InverseOf, Repair};
use crate::config::{Config, RuleLevel};
use crate::record::Record;
use crate::report::{Finding, Notice, NoticeSeverity};
use crate::rules::{
    build_index_reporting_collisions, extract_references, relation_pair_reciprocity,
    supersession_reciprocity, RULE_RELATION_PAIR_RECIPROCITY,
    RULE_RELATION_SUPERSESSION_RECIPROCITY,
};

/// The finding variants an inverse repair answers, and those whose target
/// does not exist.
pub const UNRECIPROCATED: [&str; 2] = ["supersession-unreciprocated", "pair-unreciprocated"];
/// A claim whose other half has two possible fields, one for each direction,
/// which `fix` does not choose between.
pub const DIRECTION_UNKNOWN: &str = "supersession-direction-unknown";
/// The same when the counterpart is a protected path.
pub const DIRECTION_UNKNOWN_PROTECTED: &str = "supersession-direction-unknown-protected";
/// The unreciprocated claims when the counterpart is a protected path.
pub const UNRECIPROCATED_PROTECTED: [&str; 2] = [
    "supersession-unreciprocated-protected",
    "pair-unreciprocated-protected",
];
const UNRESOLVED: [&str; 2] = ["supersession-unresolved", "pair-unresolved"];

fn enabled(config: &Config, rule: &str) -> bool {
    config
        .rules
        .get(rule)
        .is_some_and(|s| s.level != RuleLevel::Off)
}

/// Whether either reciprocity rule is on, so `fix` has inverses to repair.
pub fn any_enabled(config: &Config) -> bool {
    enabled(config, RULE_RELATION_PAIR_RECIPROCITY)
        || enabled(config, RULE_RELATION_SUPERSESSION_RECIPROCITY)
}

/// The text of the `Status` note every inverse repair carries.
pub fn status_note(status_field: &str) -> String {
    format!(
        "{status_field} is not changed: if this relation means the record's {status_field} should move (to Superseded, say), that is a separate step, and gated where the authority table names the status"
    )
}

/// One claimant asking a target field to name it.
struct Ask {
    claimant: PathBuf,
    claimant_field: String,
    id: String,
}

/// Inverse repairs for the claims in `scope` (a claimant or a target in it),
/// read from the reciprocity rules' own findings so `fix` repairs exactly what
/// `check` reports; plus a notice for each one that cannot be written.
pub fn detect(records: &[Record], scope: &[Record], config: &Config) -> (Vec<Repair>, Vec<Notice>) {
    let (index, _) = build_index_reporting_collisions(records);
    let untracked = Default::default();
    let mut findings: Vec<Finding> = Vec::new();
    if enabled(config, RULE_RELATION_SUPERSESSION_RECIPROCITY) {
        findings.extend(supersession_reciprocity(records, config, &index, &untracked).1);
    }
    if enabled(config, RULE_RELATION_PAIR_RECIPROCITY) && !config.relation_pairs.is_empty() {
        findings.extend(relation_pair_reciprocity(records, config, &index, &untracked).1);
    }
    // A finding on a record of a type the rule's `types:` does not list is not
    // reported by `check`, so `fix` does not repair it either.
    findings.retain(|f| {
        records
            .iter()
            .find(|r| r.path == f.file)
            .is_none_or(|r| config.rule_judges_type(&f.rule, &r.record_type))
    });
    let in_scope = |p: &PathBuf| scope.iter().any(|r| &r.path == p);
    let mut notices = Vec::new();
    let mut asks: BTreeMap<(PathBuf, String), Vec<Ask>> = BTreeMap::new();
    for f in &findings {
        let source = &f.action_source;
        if UNRESOLVED.contains(&source.variant) && in_scope(&f.file) {
            notices.push(warning(
                &f.file,
                format!(
                    "{}; no inverse can be written to a record that does not exist",
                    f.message
                ),
            ));
            continue;
        }
        if [DIRECTION_UNKNOWN, DIRECTION_UNKNOWN_PROTECTED].contains(&source.variant)
            && in_scope(&f.file)
        {
            notices.push(warning(&f.file, f.message.clone()));
            continue;
        }
        if !UNRECIPROCATED.contains(&source.variant)
            && !UNRECIPROCATED_PROTECTED.contains(&source.variant)
        {
            continue;
        }
        let (Some(target), Some(field), Some(crate::report::ActionValue::Text(id))) =
            (&source.target.file, &source.target.field, &source.value)
        else {
            continue;
        };
        if !in_scope(&f.file) && !in_scope(target) {
            continue;
        }
        let claimant = records.iter().find(|r| r.path == f.file);
        let claimant_field = claimant
            .and_then(|r| paired_claim_field(config, r, target, records, field))
            .unwrap_or_else(|| claimant_field(config, source.variant, field));
        asks.entry((target.clone(), field.clone()))
            .or_default()
            .push(Ask {
                claimant: f.file.clone(),
                claimant_field,
                id: id.clone(),
            });
    }
    let mut repairs = Vec::new();
    for ((target, field), asks) in asks {
        let Some(record) = records.iter().find(|r| r.path == target) else {
            continue;
        };
        // A write the editor hook would refuse an agent is never made easier
        // through `fix`: a path gate is a decider's to change.
        if config
            .authority
            .as_ref()
            .is_some_and(|a| a.protects_path(&target))
        {
            notices.push(warning(
                &target,
                format!(
                    "{} is a protected path (a path gate of the authority table): fix does not write {field} there; a decider makes the paired change by hand",
                    target.display()
                ),
            ));
            continue;
        }
        match repair_for(record, &field, &asks, config) {
            Ok(repair) => repairs.push(repair),
            Err(why) => notices.push(warning(&target, why)),
        }
    }
    (repairs, notices)
}

fn warning(subject: &std::path::Path, message: String) -> Notice {
    Notice {
        severity: NoticeSeverity::Warning,
        subject: subject.display().to_string(),
        message,
        detail: None,
    }
}

/// The field the claim is written in: the same combined field for the
/// supersession rule, the other side of the pair for a declared pair.
fn claimant_field(config: &Config, variant: &str, echo: &str) -> String {
    if variant == "supersession-unreciprocated" {
        return echo.to_string();
    }
    config
        .relation_pairs
        .iter()
        .find_map(|p| {
            if p.inverse == echo {
                Some(p.forward.clone())
            } else if p.forward == echo {
                Some(p.inverse.clone())
            } else {
                None
            }
        })
        .unwrap_or_default()
}

/// The side of its supersession pair in which `claimant` names `target`, when
/// either record's type declares the status that means replaced.
fn paired_claim_field(
    config: &Config,
    claimant: &Record,
    target: &std::path::Path,
    records: &[Record],
    echo: &str,
) -> Option<String> {
    let crate::supersession::LinkFields::Paired(pair) =
        crate::supersession::link_fields(config, &claimant.record_type)
    else {
        return None;
    };
    let target = records.iter().find(|r| r.path == target)?;
    let declares = |r: &Record| {
        config
            .record_types
            .get(&r.record_type)
            .and_then(|t| t.status_decl())
            .is_some_and(|d| d.superseded.is_some())
    };
    if !declares(claimant) && !declares(target) {
        return None;
    }
    let id = crate::values::RecordId::new(&crate::rules::record_id(target)?);
    // A record that names the target in both fields claims in the one the echo
    // is not written in.
    let mut sides = [&pair.forward, &pair.inverse];
    sides.sort_by_key(|side| side.as_str() == echo);
    sides
        .into_iter()
        .find(|field| {
            extract_references(claimant.header.get(field).unwrap_or(""))
                .iter()
                .any(|r| crate::values::RecordId::new(r) == id)
        })
        .cloned()
}

fn repair_for(
    record: &Record,
    field: &str,
    asks: &[Ask],
    config: &Config,
) -> Result<Repair, String> {
    let mut ids: Vec<&str> = Vec::new();
    for a in asks {
        if !ids.contains(&a.id.as_str()) {
            ids.push(&a.id);
        }
    }
    let first = &asks[0];
    let claimants = asks
        .iter()
        .map(|a| format!("{} {}", a.claimant.display(), a.claimant_field))
        .collect::<Vec<_>>()
        .join("; ");
    let current = record.header.get(field);
    if current.is_none() {
        if let Some(t) = config.record_types.get(&record.record_type) {
            if !t
                .declared_fields()
                .contains(&crate::values::FieldName::new(field))
            {
                return Err(format!(
                    "{claimants} asks {field} to name {}, but type '{}' does not declare {field}; the inverse is not written (declare it, or correct the claim)",
                    ids.join(", "),
                    record.record_type
                ));
            }
        }
    }
    let stated = current.unwrap_or("").trim().to_string();
    let computed = if is_empty_yaml_value(&stated) || crate::values::is_no_value_sentinel(&stated) {
        ids.join(", ")
    } else if extract_references(&stated).is_empty() {
        return Err(format!(
            "{field} holds '{stated}', which names no record, and {claimants} asks it to name {}: the existing value is not overwritten; correct one of the two records by hand",
            ids.join(", ")
        ));
    } else if let Some(inner) = stated.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        format!("[{}, {}]", inner.trim(), ids.join(", "))
    } else {
        format!("{stated}, {}", ids.join(", "))
    };
    let status_field = crate::rules::relation_field_name(
        config,
        &record.record_type,
        crate::config::RelationRole::Status,
    );
    Ok(Repair {
        record: record.path.clone(),
        field: field.to_string(),
        line: field_line(record, field),
        current_value: if current.is_none() {
            String::new()
        } else {
            stated
        },
        computed_value: computed,
        tier: 2,
        evidence: claimants,
        inverse: Some(InverseOf {
            claimant: first.claimant.clone(),
            claimant_field: first.claimant_field.clone(),
            field_absent: current.is_none(),
            ids: ids.iter().map(|i| i.to_string()).collect(),
            status_field: status_field.to_string(),
            status: status_note(status_field),
        }),
    })
}
