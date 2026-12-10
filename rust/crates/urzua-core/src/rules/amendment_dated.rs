use super::*;
use crate::section::parse_sections;
use regex::Regex;

/// `section.amendment-dated` (`MILE-88`): a record whose current status is one
/// its type declares decided (`decision_types`) has every `##` section whose
/// heading matches an `amendment_marker` pattern also match an
/// `appendable_sections` pattern, the repository's declared dated form. It
/// reads the file as it stands, so an undated amendment already in the corpus
/// is reported without a `--base`; `section.decided-body-changed` judges what
/// a diff changes.
///
/// Presence and shape of the heading only: the date is whatever the pattern
/// admits, never whether it is the day the amendment was written.
pub fn section_amendment_dated(
    records: &[Record],
    config: &Config,
    full_text: &HashMap<PathBuf, String>,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_SECTION_AMENDMENT_DATED;
    let opts: AmendmentDatedOpts = config.rule_opts(RULE_ID);
    let compile = |patterns: &[String]| -> Vec<Regex> {
        patterns.iter().filter_map(|p| Regex::new(p).ok()).collect()
    };
    let markers = compile(&opts.amendment_marker);
    let dated = compile(&opts.appendable_sections);
    let mut candidates: Vec<&Record> = records
        .iter()
        .filter(|r| opts.decision_types.contains_key(&r.record_type))
        .collect();
    candidates.sort_by(|a, b| a.path.cmp(&b.path));
    let mut findings = Vec::new();
    let mut matched = 0;
    let (population, examined) = scoped_census_records(
        config,
        PopulationUnit::Record,
        candidates,
        |record| *record,
        |record| {
            let Some(text) = full_text.get(&record.path) else {
                return Outcome::Absent;
            };
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            let status_field = relation_field_name(
                config,
                &record.record_type,
                crate::config::RelationRole::Status,
            );
            let decided = opts
                .decision_types
                .get(&record.record_type)
                .zip(record.header.get(status_field))
                .is_some_and(|(statuses, status)| statuses.iter().any(|s| s == status.trim()));
            if !decided {
                return Outcome::Absent;
            }
            let header_end = record.header.region.map_or(0, |(_, end)| end);
            let body: String = text
                .lines()
                .skip(header_end)
                .map(|l| format!("{l}\n"))
                .collect();
            for s in parse_sections(&body, header_end + 1) {
                let is_amendment = markers.iter().any(|m| m.is_match(&s.heading));
                matched += usize::from(is_amendment);
                if is_amendment && !dated.iter().any(|d| d.is_match(&s.heading)) {
                    findings.push(
                        Finding::new(
                            RULE_ID,
                            FindingSeverity::Error,
                            record.path.clone(),
                            ActionSource::new("amendment-undated").section(s.heading.as_str()),
                            format!(
                                "the amendment section `## {}` does not match a declared dated form ({})",
                                s.heading,
                                opts.appendable_sections.join(", ")
                            ),
                        )
                        .at(s.line),
                    );
                }
            }
            Outcome::Examined
        },
    );
    let population = population.with_matched_headings(matched);
    (RuleExecution::ran(RULE_ID, population, examined), findings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{RuleLevel, RuleSetting};
    use crate::rules::tests::*;

    const OK: &str = "---\nStatus: Accepted\n---\n# 1 - X\n\n## Decision\n\nWe use a table.\n\n## Amendment (2026-11-20): wider\n\nMore.\n";

    fn config() -> Config {
        let mut t = type_config(None);
        t.statuses = None;
        let mut config = config_with_types(vec![("adr", t)]);
        config.rules.insert(
            RULE_SECTION_AMENDMENT_DATED.to_string(),
            RuleSetting {
                level: RuleLevel::Error,
                decision_types: Some(
                    [("adr".to_string(), vec!["Accepted".to_string()])]
                        .into_iter()
                        .collect(),
                ),
                appendable_sections: Some(vec![r"^Amendment \(\d{4}-\d{2}-\d{2}[,)]".into()]),
                amendment_marker: Some(vec![r"^Amendment\b".into()]),
                ..Default::default()
            },
        );
        config
    }

    fn judged(text: &str) -> (RuleExecution, Vec<Finding>) {
        let r = record("docs/adr/0001-x.md", "adr", text);
        let mut full = HashMap::new();
        full.insert(r.path.clone(), text.to_string());
        section_amendment_dated(&[r], &config(), &full)
    }

    #[test]
    fn a_dated_amendment_is_clean_and_counted() {
        let (exec, found) = judged(OK);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(examined(&exec), 1);
    }

    #[test]
    fn an_undated_or_misdated_amendment_is_reported_at_its_line() {
        for heading in [
            "Amendment: wider",
            "Amendment (soon): wider",
            "Amendment 2026-11-20",
        ] {
            let text = OK.replace("Amendment (2026-11-20): wider", heading);
            let found = judged(&text).1;
            assert_eq!(found.len(), 1, "{heading}: {found:?}");
            assert_eq!(found[0].line, Some(10));
        }
    }

    #[test]
    fn a_record_not_decided_is_unexamined() {
        let text = OK
            .replace("Accepted", "Proposed")
            .replace("Amendment (2026-11-20)", "Amendment");
        let (exec, found) = judged(&text);
        assert!(found.is_empty());
        assert_eq!(examined(&exec), 0);
    }

    #[test]
    fn a_heading_that_is_no_amendment_is_not_judged() {
        let text = OK.replace("Amendment (2026-11-20): wider", "References");
        assert!(judged(&text).1.is_empty());
    }

    #[test]
    fn the_headings_matched_are_counted_and_zero_is_visible() {
        let matched = |text: &str| judged(text).0.population.unwrap().matched_headings();
        assert_eq!(matched(OK), Some(1));
        let none = OK.replace("Amendment (2026-11-20): wider", "Sketch (2026-11-20)");
        assert_eq!(matched(&none), Some(0));
        let undecided = OK.replace("Accepted", "Proposed");
        assert_eq!(matched(&undecided), Some(0));
    }
}
