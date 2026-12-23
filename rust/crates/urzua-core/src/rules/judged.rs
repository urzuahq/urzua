use super::*;
use crate::config::{RecordTypeConfig, RelationRole};

/// A record type a rule judges under a configuration, with the key paths of
/// the declarations that bring it in (`MILE-341`). Each rule owns the function
/// that answers it (`RuleDef::judged_types`); a command that reports which
/// rules judge a type reads that answer and keeps no table of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgedType {
    pub record_type: String,
    /// Key paths in the configuration, as written (`record_types.adr.statuses`),
    /// at least one.
    pub declared_by: Vec<String>,
    /// The rule judges a record of the type only on a run with `--base`.
    pub only_under_base: bool,
}

/// The types `rule` judges under `config`: its own answer, narrowed by the
/// rule's `types:` setting, which then also declares each type.
pub fn judged_types(config: &Config, def: &RuleDef) -> Vec<JudgedType> {
    let mut out = (def.judged_types)(config);
    // `scope: changed` defers every record a diff did not change, so a plain
    // run judges none (`ADR-90`).
    if config.rules.get(def.id).is_some_and(|s| s.scope.is_some()) {
        for t in &mut out {
            t.only_under_base = true;
            t.declared_by.push(rule_option(def.id, "scope"));
        }
    }
    if let Some(listed) = config.rules.get(def.id).and_then(|s| s.types.as_ref()) {
        out.retain(|t| listed.contains(&t.record_type));
        for t in &mut out {
            t.declared_by.push(rule_option(def.id, "types"));
        }
    }
    out
}

/// The key path of one option of a rule's entry, as the configuration writes it.
fn rule_option(rule: &str, option: &str) -> String {
    format!("rules[\"{rule}\"].{option}")
}

fn at(record_type: &str, key: &str) -> String {
    format!("record_types.{record_type}.{key}")
}

fn pick(config: &Config, f: impl Fn(&str, &RecordTypeConfig) -> Vec<String>) -> Vec<JudgedType> {
    config
        .record_types
        .iter()
        .filter_map(|(name, rt)| {
            let declared_by = f(name, rt);
            (!declared_by.is_empty()).then(|| JudgedType {
                record_type: name.clone(),
                declared_by,
                only_under_base: false,
            })
        })
        .collect()
}

fn under_base(mut types: Vec<JudgedType>) -> Vec<JudgedType> {
    for t in &mut types {
        t.only_under_base = true;
    }
    types
}

/// The rule judges no record of any type: its subject is the configuration,
/// files that are not records, a diff's paths or the run itself.
pub fn judges_no_type(_: &Config) -> Vec<JudgedType> {
    Vec::new()
}

/// Every record type: the rule reads a file name, a body or an identity, which
/// every record has, whatever the type declares.
pub fn judges_every_type(config: &Config) -> Vec<JudgedType> {
    pick(config, |name, _| vec![format!("record_types.{name}")])
}

/// Every type that has a header to read.
pub fn judges_headed_types(config: &Config) -> Vec<JudgedType> {
    pick(config, |name, rt| {
        if rt.has_no_header() {
            Vec::new()
        } else {
            vec![format!("record_types.{name}")]
        }
    })
}

fn headed_with(
    config: &Config,
    f: impl Fn(&str, &RecordTypeConfig) -> Vec<String>,
) -> Vec<JudgedType> {
    pick(config, |name, rt| {
        if rt.has_no_header() {
            Vec::new()
        } else {
            f(name, rt)
        }
    })
}

pub fn judges_required_fields(config: &Config) -> Vec<JudgedType> {
    let required = required_fields_by_type(config);
    headed_with(config, |name, _| {
        match required.get(name).is_some_and(|f| !f.is_empty()) {
            true => vec![at(name, "required_fields")],
            false => Vec::new(),
        }
    })
}

pub fn judges_known_fields(config: &Config) -> Vec<JudgedType> {
    let known = known_fields_by_type(config);
    headed_with(config, |name, _| {
        match known.get(name).is_some_and(|f| !f.is_empty()) {
            true => vec![at(name, "known_fields")],
            false => Vec::new(),
        }
    })
}

/// A field-list key naming `field` on the type, `required_fields` first.
fn declaring_key(name: &str, rt: &RecordTypeConfig, field: &str) -> Option<String> {
    if rt.required_fields.iter().any(|f| f == field) {
        Some(at(name, "required_fields"))
    } else if rt.known_fields.iter().flatten().any(|f| f == field) {
        Some(at(name, "known_fields"))
    } else {
        None
    }
}

pub fn judges_declared_fields(config: &Config) -> Vec<JudgedType> {
    let declared = declared_fields_by_type(config);
    headed_with(config, |name, rt| {
        if declared.get(name).is_none_or(|f| f.is_empty()) {
            return Vec::new();
        }
        let mut keys = Vec::new();
        if !rt.required_fields.is_empty() {
            keys.push(at(name, "required_fields"));
        }
        if rt.known_fields.as_ref().is_some_and(|f| !f.is_empty()) {
            keys.push(at(name, "known_fields"));
        }
        keys
    })
}

pub fn judges_field_values(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| {
        match rt.field_values.as_ref().is_some_and(|m| !m.is_empty()) {
            true => vec![at(name, "field_values")],
            false => Vec::new(),
        }
    })
}

pub fn judges_field_formats(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| {
        match rt.field_formats.as_ref().is_some_and(|m| !m.is_empty()) {
            true => vec![at(name, "field_formats")],
            false => Vec::new(),
        }
    })
}

pub fn judges_pointer_or_narrative_fields(config: &Config) -> Vec<JudgedType> {
    let pointer = pointer_fields_by_type(config);
    let narrative = narrative_fields_by_type(config);
    headed_with(config, |name, _| {
        let mut keys = Vec::new();
        if pointer.get(name).is_some_and(|f| !f.is_empty()) {
            keys.push(at(name, "pointer_fields"));
        }
        if narrative.get(name).is_some_and(|f| !f.is_empty()) {
            keys.push(at(name, "narrative_fields"));
        }
        keys
    })
}

/// The pointer and narrative fields `pointer.target-status` reads: its
/// `fields` option, when set, leaves the others out of its population.
pub fn judges_pointer_status_fields(config: &Config) -> Vec<JudgedType> {
    let listed = config
        .rules
        .get(RULE_POINTER_TARGET_STATUS)
        .and_then(|s| s.fields.clone());
    let pointer = pointer_fields_by_type(config);
    let narrative = narrative_fields_by_type(config);
    headed_with(config, |name, _| {
        let reads = |declared: Option<&Vec<String>>| {
            declared.is_some_and(|f| {
                f.iter()
                    .any(|field| listed.as_ref().is_none_or(|l| l.contains(field)))
            })
        };
        let mut keys = Vec::new();
        if reads(pointer.get(name)) {
            keys.push(at(name, "pointer_fields"));
        }
        if reads(narrative.get(name)) {
            keys.push(at(name, "narrative_fields"));
        }
        if !keys.is_empty() && listed.is_some() {
            keys.push(rule_option(RULE_POINTER_TARGET_STATUS, "fields"));
        }
        keys
    })
}

pub fn judges_pointer_fields(config: &Config) -> Vec<JudgedType> {
    let pointer = pointer_fields_by_type(config);
    headed_with(config, |name, _| {
        match pointer.get(name).is_some_and(|f| !f.is_empty()) {
            true => vec![at(name, "pointer_fields")],
            false => Vec::new(),
        }
    })
}

pub fn judges_narrative_fields(config: &Config) -> Vec<JudgedType> {
    let narrative = narrative_fields_by_type(config);
    headed_with(config, |name, _| {
        match narrative.get(name).is_some_and(|f| !f.is_empty()) {
            true => vec![at(name, "narrative_fields")],
            false => Vec::new(),
        }
    })
}

/// A type with a `pointer_fields` entry that declares `targets`, or the
/// carrier of a relation pair's forward field with `target_types`.
pub fn judges_target_constrained_fields(config: &Config) -> Vec<JudgedType> {
    let constrained = crate::pointer_targets::constraints(config);
    headed_with(config, |name, rt| {
        let Some(fields) = constrained.get(name).filter(|f| !f.is_empty()) else {
            return Vec::new();
        };
        let declared_targets = config
            .pointer_targets
            .get(name)
            .is_some_and(|f| !f.is_empty());
        let mut keys = Vec::new();
        if declared_targets && rt.pointer_fields.is_some() {
            keys.push(at(name, "pointer_fields"));
        }
        if fields.len() > usize::from(declared_targets) || !declared_targets {
            keys.push("relation_pairs".to_string());
        }
        keys
    })
}

/// A type whose declared fields hold every role's field (the same gate
/// `declared_slots_for_roles` applies to a record).
fn declares_roles(
    config: &Config,
    name: &str,
    rt: &RecordTypeConfig,
    roles: &[RelationRole],
) -> Vec<String> {
    let declared = declared_fields_by_type(config);
    let Some(declared) = declared.get(name) else {
        return Vec::new();
    };
    let mut keys = Vec::new();
    for role in roles {
        let field = rt.relation_field(*role);
        if !declared.contains(field) {
            return Vec::new();
        }
        keys.extend(declaring_key(name, rt, field));
    }
    keys.dedup();
    keys
}

/// A headed type whose records can hold evidence: it declares the locator
/// field, or itemises its delivery in a Done-means section whose clauses cite it.
pub fn judges_evidence_holders(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| {
        let mut keys = declares_roles(config, name, rt, &[RelationRole::EmbodimentLocator]);
        let items = rt
            .status_decl()
            .is_some_and(|d| d.delivery.is_some_and(|d| d.items.is_some()));
        if items {
            keys.push(at(name, "statuses.delivery.items"));
        }
        keys
    })
}

pub fn judges_supersession_field(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| {
        declares_roles(config, name, rt, &[RelationRole::Supersession])
    })
}

pub fn judges_embodiment_locator_field(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| {
        declares_roles(config, name, rt, &[RelationRole::EmbodimentLocator])
    })
}

pub fn judges_embodiment_state_and_locator(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| {
        declares_roles(
            config,
            name,
            rt,
            &[
                RelationRole::EmbodimentState,
                RelationRole::EmbodimentLocator,
            ],
        )
    })
}

pub fn judges_claim_periods_under_base(config: &Config) -> Vec<JudgedType> {
    under_base(judges_claim_periods(config))
}

/// A type holding both the status and the embodiment state, with an accepted
/// status to judge the claim by: its own success terminals, or the rule's
/// `accepted_statuses` standing in.
pub fn judges_embodiment_state_and_status(config: &Config) -> Vec<JudgedType> {
    let fallback = config
        .rules
        .get(RULE_EMBODIMENT_REQUIRES_ACCEPTED_STATUS)
        .and_then(|s| s.accepted_statuses.as_ref())
        .is_some_and(|s| !s.is_empty());
    headed_with(config, |name, rt| {
        let mut keys = declares_roles(
            config,
            name,
            rt,
            &[RelationRole::Status, RelationRole::EmbodimentState],
        );
        let own = rt.status_decl().is_some_and(|d| !d.success.is_empty());
        if keys.is_empty() || !(own || fallback) {
            return Vec::new();
        }
        keys.push(if own {
            at(name, "statuses.success")
        } else {
            rule_option(
                RULE_EMBODIMENT_REQUIRES_ACCEPTED_STATUS,
                "accepted_statuses",
            )
        });
        keys
    })
}

/// A type that carries a side of a relation pair the rule reads.
fn pair_carriers(
    config: &Config,
    keep: impl Fn(&crate::config::RelationPair) -> bool,
) -> Vec<JudgedType> {
    let declared = declared_fields_by_type(config);
    headed_with(config, |name, rt| {
        let mut keys = Vec::new();
        for pair in config.relation_pairs.iter().filter(|p| keep(p)) {
            let carried = pair
                .types
                .as_ref()
                .is_none_or(|types| types.iter().any(|t| t == name));
            let Some(declared) = declared.get(name).filter(|_| carried) else {
                continue;
            };
            for field in [&pair.forward, &pair.inverse] {
                if declared.contains(field.as_str()) {
                    keys.extend(declaring_key(name, rt, field));
                }
            }
        }
        keys.dedup();
        keys
    })
}

pub fn judges_relation_pair_fields(config: &Config) -> Vec<JudgedType> {
    pair_carriers(config, |_| true)
}

pub fn judges_acyclic_pair_fields(config: &Config) -> Vec<JudgedType> {
    pair_carriers(config, |p| p.acyclic)
}

pub fn judges_blocked_or_progress(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| {
        let Some(decl) = rt.status_decl() else {
            return Vec::new();
        };
        let mut keys = Vec::new();
        if !decl.blocked.is_empty() {
            keys.push(at(name, "statuses.blocked"));
        }
        if !decl.progress.is_empty() {
            keys.push(at(name, "statuses.progress"));
        }
        keys
    })
}

fn with_status_decl(
    config: &Config,
    key: &'static str,
    has: impl Fn(&crate::status_model::StatusDecl) -> bool,
) -> Vec<JudgedType> {
    headed_with(config, |name, rt| match rt.status_decl() {
        Some(decl) if has(&decl) => vec![at(name, key)],
        _ => Vec::new(),
    })
}

pub fn judges_status_values(config: &Config) -> Vec<JudgedType> {
    with_status_decl(config, "statuses.values", |d| !d.values.is_empty())
}

pub fn judges_status_require(config: &Config) -> Vec<JudgedType> {
    with_status_decl(config, "statuses.require", |d| !d.require.is_empty())
}

pub fn judges_status_forbid(config: &Config) -> Vec<JudgedType> {
    with_status_decl(config, "statuses.forbid", |d| !d.forbid.is_empty())
}

pub fn judges_status_delivery(config: &Config) -> Vec<JudgedType> {
    with_status_decl(config, "statuses.delivery", |d| d.delivery.is_some())
}

pub fn judges_delivery_items(config: &Config) -> Vec<JudgedType> {
    with_status_decl(config, "statuses.delivery.items", |d| {
        d.delivery.as_ref().is_some_and(|d| d.items.is_some())
    })
}

pub fn judges_superseded_status(config: &Config) -> Vec<JudgedType> {
    with_status_decl(config, "statuses.superseded", |d| d.superseded.is_some())
}

pub fn judges_status_transitions(config: &Config) -> Vec<JudgedType> {
    under_base(with_status_decl(config, "statuses.transitions", |d| {
        d.has_transitions()
    }))
}

/// Records whose status is a success terminal, or whichever statuses the
/// rule's own `statuses` setting lists.
pub fn judges_success_statuses(config: &Config) -> Vec<JudgedType> {
    let listed = config
        .rules
        .get(RULE_EVIDENCE_ACCEPTED_UNCITED)
        .is_some_and(|s| s.statuses.is_some());
    if listed {
        return headed_with(config, |name, _| {
            vec![
                rule_option(RULE_EVIDENCE_ACCEPTED_UNCITED, "statuses"),
                at(name, "statuses"),
            ]
        });
    }
    with_status_decl(config, "statuses.success", |d| !d.success.is_empty())
}

/// A type some `part_of: true` pointer field may name as a parent: it lists the
/// type among its targets, or constrains none.
pub fn judges_part_of_parents(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, _| {
        let parent = config.part_of.iter().find(|(record_type, field)| {
            config
                .pointer_targets
                .get(*record_type)
                .and_then(|fields| fields.get(*field))
                .is_none_or(|targets| targets.is_empty() || targets.iter().any(|t| t == name))
        });
        match parent {
            Some((record_type, _)) => vec![at(record_type, "pointer_fields")],
            None => Vec::new(),
        }
    })
}

pub fn judges_schedule_target(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| {
        let declared = rt.schedule_target().is_some();
        match declared {
            true => vec![at(name, "schedule.target")],
            false => Vec::new(),
        }
    })
}

pub fn judges_schedule_require_priority(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| {
        match rt.schedule_require_priority().is_some() {
            true => vec![at(name, "schedule.require_priority")],
            false => Vec::new(),
        }
    })
}

pub fn judges_schedule_max_in(config: &Config) -> Vec<JudgedType> {
    headed_with(config, |name, rt| match rt.schedule_max_in().is_some() {
        true => vec![at(name, "schedule.max_in")],
        false => Vec::new(),
    })
}

/// A headed type that declares a field the rule's setting names.
fn declaring_listed_field(
    config: &Config,
    rule: &str,
    option: &str,
    listed: Vec<String>,
) -> Vec<JudgedType> {
    let declared = declared_fields_by_type(config);
    headed_with(config, |name, rt| {
        let Some(declared) = declared.get(name) else {
            return Vec::new();
        };
        let mut keys = Vec::new();
        for field in &listed {
            if declared.contains(field.as_str()) {
                keys.extend(declaring_key(name, rt, field));
            }
        }
        if keys.is_empty() {
            return keys;
        }
        keys.push(rule_option(rule, option));
        keys.dedup();
        keys
    })
}

pub fn judges_date_fields(config: &Config) -> Vec<JudgedType> {
    let listed = config
        .rules
        .get(RULE_DATE_FIELD_VALID)
        .and_then(|s| s.date_fields.clone())
        .unwrap_or_default();
    declaring_listed_field(config, RULE_DATE_FIELD_VALID, "date_fields", listed)
}

/// A type declaring both ends of some `date_order` entry.
pub fn judges_date_order(config: &Config) -> Vec<JudgedType> {
    let pairs = config
        .rules
        .get(RULE_DATE_FIELD_ORDER)
        .and_then(|s| s.date_order.clone())
        .unwrap_or_default();
    let declared = declared_fields_by_type(config);
    headed_with(config, |name, rt| {
        let both = declared.get(name).is_some_and(|d| {
            pairs
                .iter()
                .any(|p| d.contains(p.earlier.as_str()) && d.contains(p.later.as_str()))
        });
        if !both {
            return Vec::new();
        }
        let mut keys: Vec<String> = pairs
            .iter()
            .flat_map(|p| [&p.earlier, &p.later])
            .filter_map(|f| declaring_key(name, rt, f))
            .collect();
        keys.push(rule_option(RULE_DATE_FIELD_ORDER, "date_order"));
        keys.dedup();
        keys
    })
}

/// A type named by a `periods` entry that holds the locator field a claim is
/// read from.
pub fn judges_claim_periods(config: &Config) -> Vec<JudgedType> {
    let periods = config
        .rules
        .get(RULE_EMBODIMENT_CLAIM_EXPIRED)
        .and_then(|s| s.periods.clone())
        .unwrap_or_default();
    headed_with(config, |name, rt| {
        let named = periods.iter().any(|p| p.record_type == name);
        let mut keys = declares_roles(config, name, rt, &[RelationRole::EmbodimentLocator]);
        if !named || keys.is_empty() {
            return Vec::new();
        }
        keys.push(rule_option(RULE_EMBODIMENT_CLAIM_EXPIRED, "periods"));
        keys
    })
}

pub fn judges_version_bump(config: &Config) -> Vec<JudgedType> {
    under_base(pick(config, |name, rt| match rt.version_bump() {
        Some(_) => vec![at(name, "revision_log.version_bump")],
        None => Vec::new(),
    }))
}

fn sections_with(
    config: &Config,
    key: &'static str,
    has: impl Fn(&crate::document_model::SectionsDecl) -> bool,
) -> Vec<JudgedType> {
    pick(config, |name, rt| {
        let sections = crate::document_model::declared_model(name, rt)
            .ok()
            .flatten()
            .and_then(|m| m.sections);
        match sections {
            Some(s) if has(&s) => vec![at(name, key)],
            _ => Vec::new(),
        }
    })
}

pub fn judges_sections_required(config: &Config) -> Vec<JudgedType> {
    sections_with(config, "sections.required", |s| !s.required.is_empty())
}

pub fn judges_sections_shape(config: &Config) -> Vec<JudgedType> {
    sections_with(config, "sections.required", |s| {
        s.required.iter().any(|r| r.shape.is_some())
    })
}

pub fn judges_unique_headings(config: &Config) -> Vec<JudgedType> {
    sections_with(config, "sections.unique_headings", |s| s.unique_headings)
}

pub fn judges_no_skipped_levels(config: &Config) -> Vec<JudgedType> {
    sections_with(config, "sections.no_skipped_levels", |s| {
        s.no_skipped_levels
    })
}

pub fn judges_section_order(config: &Config) -> Vec<JudgedType> {
    sections_with(config, "sections.order", |s| s.order.is_some())
}

/// The types of the suppression role: the records `waiver.matches-nothing`
/// reads.
pub fn judges_suppression_type(config: &Config) -> Vec<JudgedType> {
    pick(config, |name, rt| {
        match rt.role == Some(crate::config::TypeRole::Suppression) {
            true => vec![at(name, "role")],
            false => Vec::new(),
        }
    })
}

/// A type that lays its records out as folders.
pub fn judges_folder_layout(config: &Config) -> Vec<JudgedType> {
    pick(config, |name, rt| match rt.folder_entry() {
        Some(_) => vec![at(name, "layout")],
        None => Vec::new(),
    })
}

/// Every headed type, on a run with `--base`: the rule compares a record with
/// its merge-base text.
pub fn judges_headed_types_under_base(config: &Config) -> Vec<JudgedType> {
    under_base(judges_headed_types(config))
}

/// Every type, on a run with `--base`.
pub fn judges_every_type_under_base(config: &Config) -> Vec<JudgedType> {
    under_base(judges_every_type(config))
}

/// The types `section.amendment-dated` judges: those `decision_types` names, on
/// every run, since it reads the file as it stands.
pub fn judges_amendment_dated(config: &Config) -> Vec<JudgedType> {
    let decision = config
        .rules
        .get(RULE_SECTION_AMENDMENT_DATED)
        .and_then(|s| s.decision_types.clone())
        .unwrap_or_default();
    pick(config, |name, _| match decision.contains_key(name) {
        true => vec![rule_option(RULE_SECTION_AMENDMENT_DATED, "decision_types")],
        false => Vec::new(),
    })
}

/// The types `section.decided-body-changed` freezes, on a run with `--base`.
pub fn judges_decision_types(config: &Config) -> Vec<JudgedType> {
    let decision = config
        .rules
        .get(RULE_SECTION_DECIDED_BODY_CHANGED)
        .and_then(|s| s.decision_types.clone())
        .unwrap_or_default();
    under_base(pick(config, |name, _| match decision.contains_key(name) {
        true => vec![rule_option(
            RULE_SECTION_DECIDED_BODY_CHANGED,
            "decision_types",
        )],
        false => Vec::new(),
    }))
}

/// Every headed type, where a change reaches it: the rule reads the status
/// field of each changed record, declared or defaulted. A configuration that
/// declares no `authority` does not run the rule, so it judges nothing there.
pub fn judges_status_field_under_base(config: &Config) -> Vec<JudgedType> {
    if config.authority.is_none() {
        return Vec::new();
    }
    under_base(judges_headed_types(config))
}
