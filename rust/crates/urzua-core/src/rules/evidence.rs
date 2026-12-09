use super::*;
use crate::embodiment_model::Evidence;

/// Where one citing entry of a record's `evidenced_by` was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EvidenceSource {
    /// A locator in the record's own `Realized-by` field.
    RealizedBy,
    /// A `Verifies:` comment in a file under `test_paths`.
    BackPointer,
}

/// One test, file or proof that cites a record (`MILE-378`): the reverse of
/// `Realized-by`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct EvidenceEntry {
    pub path: String,
    /// The 1-indexed line of the comment, or the first line of a locator's
    /// `L<n>` range; absent for a whole-file or symbol locator.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub tier: Evidence,
    pub source: EvidenceSource,
}

/// Everything that cites `record`: its `Realized-by` locators at a tier the
/// `embodiment` declaration names, then every `Verifies:` back-pointer the
/// evidence collector read for it, which is test tier.
pub fn evidenced_by(
    record: &Record,
    config: &Config,
    back_pointed: &BackPointerEvidence,
) -> Vec<EvidenceEntry> {
    let declared: Vec<&Evidence> = config
        .embodiment
        .tiers
        .iter()
        .map(|t| &t.evidence)
        .collect();
    let field = relation_field_name(
        config,
        &record.record_type,
        crate::config::RelationRole::EmbodimentLocator,
    );
    let mut out = Vec::new();
    for (prefix, raw) in record
        .header
        .get(field)
        .map(crate::locator::realized_by_entries)
        .unwrap_or_default()
    {
        let Some(tier) = declared
            .iter()
            .find(|t| t.as_str() == prefix)
            .map(|t| (*t).clone())
        else {
            continue;
        };
        let (path, line) = match crate::locator::parse_locator(raw) {
            Ok(l) => {
                let line = match l.scope {
                    Some(crate::locator::Scope::Range { start, .. }) => Some(start),
                    _ => None,
                };
                (l.path, line)
            }
            Err(_) => (normalize_locator(raw), None),
        };
        out.push(EvidenceEntry {
            path,
            line,
            tier,
            source: EvidenceSource::RealizedBy,
        });
    }
    for (file, line) in back_pointed
        .test_citations
        .get(&record.path)
        .into_iter()
        .flatten()
    {
        out.push(EvidenceEntry {
            path: file.to_string_lossy().into_owned(),
            line: Some(*line),
            tier: Evidence::Test,
            source: EvidenceSource::BackPointer,
        });
    }
    out
}

/// Rule (`MILE-378`): a record of a type and status the configuration names
/// that nothing cites at one of the listed tiers. The eligible records are
/// those matching `types` (every type when omitted) and `statuses` (the type's
/// declared `success` statuses when omitted), so a declaration that matches no
/// record reports eligible 0 rather than a clean pass.
pub fn evidence_accepted_uncited(
    records: &[Record],
    config: &Config,
    back_pointed: &BackPointerEvidence,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_EVIDENCE_ACCEPTED_UNCITED;
    let setting = config.rules.get(RULE_ID);
    let types = setting.and_then(|s| s.types.as_ref());
    let statuses = setting.and_then(|s| s.statuses.as_ref());
    let tiers: Vec<Evidence> = setting.and_then(|s| s.tiers.clone()).unwrap_or_default();
    let declared = statuses_by_type(config);
    let status_of = |record: &Record| -> Option<String> {
        let field = relation_field_name(
            config,
            &record.record_type,
            crate::config::RelationRole::Status,
        );
        declared_value(record, field)
            .ok()
            .map(|v| v.trim().to_string())
    };
    let candidates: Vec<&Record> = records
        .iter()
        .filter(|r| types.is_none_or(|t| t.contains(&r.record_type)))
        .filter(|r| {
            // A headerless type has no status to read; the census counts it
            // out of scope rather than leaving it uncounted.
            if config
                .record_types
                .get(&r.record_type)
                .is_some_and(|t| t.has_no_header())
            {
                return true;
            }
            let Some(status) = status_of(r) else {
                return false;
            };
            match statuses {
                Some(listed) => listed.iter().any(|s| s.trim() == status),
                None => declared
                    .get(&r.record_type)
                    .is_some_and(|d| d.success.iter().any(|s| s.trim() == status)),
            }
        })
        .collect();
    let tier_names: Vec<&str> = tiers.iter().map(|t| t.as_str()).collect();
    let mut findings = Vec::new();
    let (population, examined) = scoped_census_records(
        config,
        PopulationUnit::Record,
        candidates,
        |record| *record,
        |record| {
            let cited = evidenced_by(record, config, back_pointed)
                .iter()
                .any(|e| tiers.contains(&e.tier));
            if !cited {
                findings.push(Finding::new(
                    RULE_ID,
                    FindingSeverity::Error,
                    record.path.clone(),
                    ActionSource::new("accepted-uncited"),
                    format!(
                        "'{}' is {} and nothing cites it at the {} tier: no `Realized-by` locator and no `Verifies:` comment at that tier",
                        record_id(record).unwrap_or_else(|| record.path.display().to_string()),
                        status_of(record).unwrap_or_default(),
                        tier_names.join(" or ")
                    ),
                ));
            }
            Outcome::Examined
        },
    );
    (RuleExecution::ran(RULE_ID, population, examined), findings)
}
