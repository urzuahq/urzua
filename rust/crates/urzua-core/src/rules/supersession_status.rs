use super::*;
use crate::supersession::{filing_order, Agreement, LinkFields, Supersessions};

/// Rule (`ADR-117`): on a type that declares `statuses.superseded`, a record's
/// status and its supersession links say the same thing. Links are read from
/// both ends, whichever record wrote them; a link only one side wrote is
/// `relation.supersession-reciprocity`'s.
pub fn supersession_status<'a>(
    records: &'a [Record],
    config: &'a Config,
    index: &RecordIndex<'a>,
) -> (RuleExecution, Vec<Finding>) {
    let mut findings = Vec::new();
    let supersessions = Supersessions::read(records, config, index);
    let candidates: Vec<&'a Record> = records
        .iter()
        .filter(|r| supersessions.superseded_status(r).is_some())
        .collect();
    let check = SupersessionStatusCheck {
        config,
        supersessions: &supersessions,
    };
    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Record,
        candidates,
        |record| *record,
        |record| check.judge(record, &mut findings),
    );
    (
        RuleExecution::ran(
            RULE_RELATION_SUPERSESSION_STATUS,
            population,
            examined_records,
        ),
        findings,
    )
}

struct SupersessionStatusCheck<'s, 'a> {
    config: &'a Config,
    supersessions: &'s Supersessions<'a>,
}

enum Way {
    /// `urzua supersede` as anyone may run it.
    Command(Vec<String>),
    /// The same command, which only a gate's decider may apply.
    Gated(Vec<String>, String),
    Refused(String),
}

impl Way {
    fn describe(&self) -> String {
        match self {
            Way::Command(argv) => format!(
                "`{}` lists what is missing, and with --apply --reason writes it, once the person who decides has asked for it",
                argv.join(" ")
            ),
            Way::Gated(argv, gate) => format!("`{}` lists what is missing ({gate})", argv.join(" ")),
            Way::Refused(why) => format!("`urzua supersede` cannot complete it: {why}"),
        }
    }
}

impl<'a> SupersessionStatusCheck<'_, 'a> {
    fn judge(&self, record: &'a Record, findings: &mut Vec<Finding>) -> Outcome {
        if record.header.is_unreadable() {
            return Outcome::Unreadable;
        }
        match self.supersessions.agreement(record) {
            Agreement::NotJudged => return Outcome::Absent,
            Agreement::Agrees => {}
            Agreement::StatusNotMoved(by) => findings.push(self.status_not_moved(record, &by)),
            // One finding for the two. The number picks the record it sits on
            // and does not say which is old, so the editor hook lets a record
            // be accepted over this finding whichever record carries it.
            Agreement::BothAccepted(others) => findings.extend(
                others
                    .into_iter()
                    .filter(|other| filing_order(record) < filing_order(other))
                    .map(|other| self.both_accepted(record, other)),
            ),
            Agreement::NoReplacement(named) => findings.push(self.no_replacement(record, &named)),
        }
        Outcome::Examined
    }

    fn status_not_moved(&self, record: &'a Record, by: &[&'a Record]) -> Finding {
        let field = self.status_field(record);
        let ways: Vec<Way> = by.iter().map(|new| self.way(record, new)).collect();
        let action = match ways.iter().find(|w| !matches!(w, Way::Refused(_))) {
            Some(Way::Command(argv)) => {
                ActionSource::new("superseded-status-not-moved").argv(argv.iter().cloned())
            }
            Some(_) => ActionSource::new("superseded-status-not-moved-gated")
                .field(field)
                .text(self.superseded(record)),
            None => ActionSource::new("superseded-status-not-reachable"),
        };
        Finding::new(
            RULE_RELATION_SUPERSESSION_STATUS,
            FindingSeverity::Error,
            record.path.clone(),
            action,
            format!(
                "{field} is '{}', but {} replaced this record: {}",
                self.status(record),
                self.with_statuses(by),
                ways.iter()
                    .map(Way::describe)
                    .collect::<Vec<_>>()
                    .join("; or ")
            ),
        )
    }

    fn both_accepted(&self, record: &'a Record, other: &'a Record) -> Finding {
        Finding::new(
            RULE_RELATION_SUPERSESSION_STATUS,
            FindingSeverity::Error,
            record.path.clone(),
            ActionSource::new("superseded-side-unknown"),
            format!(
                "{} and {} are linked as a supersession and both read as accepted, and {} does not say which replaced the other. If {} replaced {}: {}. If {} replaced {}: {}",
                id(record),
                id(other),
                self.link_field(record),
                id(other),
                id(record),
                self.way(record, other).describe(),
                id(record),
                id(other),
                self.way(other, record).describe(),
            ),
        )
    }

    fn no_replacement(&self, record: &Record, named: &[&Record]) -> Finding {
        let link = self.link_field(record);
        let why = if named.is_empty() {
            "no link names a record that replaced it".to_string()
        } else {
            format!(
                "its links lead to no record that was accepted ({})",
                self.with_statuses(named)
            )
        };
        Finding::new(
            RULE_RELATION_SUPERSESSION_STATUS,
            FindingSeverity::Error,
            record.path.clone(),
            ActionSource::new("superseded-without-replacement"),
            format!(
                "{} is '{}', but {why}: `urzua supersede {} --with <the accepted record that replaced it>` names one in {link}; if none did, correct the status and remove the link",
                self.status_field(record),
                self.status(record),
                id(record),
            ),
        )
    }

    /// How `old` comes to read as replaced by `new`: what `urzua supersede`
    /// would do, asked of the plan it writes from.
    fn way(&self, old: &'a Record, new: &'a Record) -> Way {
        match crate::supersede::plan(self.config, self.supersessions, old, new) {
            Err(why) => Way::Refused(why.message),
            Ok(plan) => {
                let argv = crate::supersede::preview_argv(&id(old), &id(new));
                match crate::supersede::gate_refusal(self.config, &plan, None) {
                    Some(gate) => Way::Gated(argv, gate),
                    None => Way::Command(argv),
                }
            }
        }
    }

    /// The field `record` names its replacement in.
    fn link_field(&self, record: &Record) -> &str {
        match self.supersessions.fields(&record.record_type) {
            LinkFields::Paired(pair) => &pair.inverse,
            LinkFields::TwoWay(_) | LinkFields::Undeclared => relation_field_name(
                self.config,
                &record.record_type,
                crate::config::RelationRole::Supersession,
            ),
        }
    }

    fn with_statuses(&self, records: &[&Record]) -> String {
        records
            .iter()
            .map(|r| format!("{} ({} '{}')", id(r), self.status_field(r), self.status(r)))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn status_field(&self, record: &Record) -> &str {
        relation_field_name(
            self.config,
            &record.record_type,
            crate::config::RelationRole::Status,
        )
    }

    fn status<'r>(&self, record: &'r Record) -> &'r str {
        record
            .header
            .get(self.status_field(record))
            .unwrap_or_default()
    }

    fn superseded(&self, record: &Record) -> &str {
        self.supersessions
            .superseded_status(record)
            .unwrap_or_default()
    }
}

fn id(record: &Record) -> String {
    record_id(record).unwrap_or_else(|| record.path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::*;

    const STATUSES: &str = "statuses: {values: [Draft, Live, Refused, Replaced, Dropped], success: [Live], failure: [Refused, Replaced, Dropped], initial: [Draft], transitions: {Draft: [Live, Refused], Live: [Replaced, Dropped]}";

    /// Types `old` and `new` with the same two link fields, one pair.
    fn two_fields(key: &str, pair: &str) -> Config {
        let types: String = ["old", "new"]
            .iter()
            .map(|t| format!("  {t}:\n    dir: docs/{t}\n    prefix: {}\n    required_fields: [State]\n    known_fields: [Replaces, Replaced-by]\n    relation_fields: {{status: State, supersession: Replaces}}\n    {STATUSES}{key}}}\n", t.to_uppercase()))
            .collect();
        crate::config::parse(&format!("schema_version: 2\nrecord_types:\n{types}relation_pairs:\n  - {{name: replacement, forward: Replaces, inverse: Replaced-by, reciprocity: required{pair}}}\n")).unwrap()
    }

    fn one_field() -> Config {
        crate::config::parse(&format!("schema_version: 2\nrecord_types:\n  old:\n    dir: docs/old\n    prefix: OLD\n    required_fields: [State]\n    known_fields: [Swap]\n    relation_fields: {{status: State, supersession: Swap}}\n    {STATUSES}, superseded: Replaced}}\n")).unwrap()
    }

    const KEY: &str = ", superseded: Replaced";

    fn rec(id: &str, state: &str, fields: &str) -> Record {
        let kind = id.split('-').next().unwrap().to_lowercase();
        record_with_prefix(
            &format!("docs/{kind}/{id}-x.md"),
            &kind,
            &kind.to_uppercase(),
            &format!("---\nState: {state}\n{fields}---\n"),
        )
    }

    fn run(config: &Config, records: &[Record]) -> (RuleExecution, Vec<Finding>) {
        let index = build_normalized_index(records);
        supersession_status(records, config, &index)
    }

    /// Each finding as its variant and the file name it is on.
    fn found(config: &Config, records: &[Record]) -> Vec<(&'static str, String)> {
        run(config, records)
            .1
            .iter()
            .map(|f| {
                (
                    f.action_source.variant,
                    f.file.file_stem().unwrap().to_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    const NOT_MOVED: &str = "superseded-status-not-moved";
    const CANNOT_MOVE: &str = "superseded-status-not-reachable";
    const NO_REPLACEMENT: &str = "superseded-without-replacement";
    const UNKNOWN_SIDE: &str = "superseded-side-unknown";

    #[test]
    fn an_accepted_record_with_an_accepted_replacement_is_reported_on_the_old_side() {
        let config = two_fields(KEY, "");
        for (old_link, new_link) in [
            ("Replaced-by: OLD-2\n", "Replaces: OLD-1\n"),
            ("", "Replaces: OLD-1\n"),
            ("Replaced-by: OLD-2\n", ""),
        ] {
            let records = [
                rec("OLD-1", "Live", old_link),
                rec("OLD-2", "Live", new_link),
            ];
            assert_eq!(
                found(&config, &records),
                [(NOT_MOVED, "OLD-1-x".to_string())],
                "{old_link:?} {new_link:?}"
            );
        }
        let records = [
            rec("OLD-1", "Live", ""),
            rec("OLD-2", "Live", "Replaces: OLD-1\n"),
        ];
        let (_, findings) = run(&config, &records);
        let message = &findings[0].message;
        assert!(
            message.contains("`urzua supersede OLD-1 --with OLD-2` lists what is missing"),
            "{message}"
        );
        assert_eq!(
            findings[0].action_source.target.argv.as_deref(),
            Some(&crate::supersede::preview_argv("OLD-1", "OLD-2")[..])
        );
    }

    #[test]
    fn a_move_a_gate_reserves_is_an_edit_for_its_decider() {
        let mut config = two_fields(KEY, "");
        let gated = |gate: &str| -> crate::authority::AuthorityDecl {
            yaml_serde::from_str(&format!(
                "deciders: {{board: {{logins: [ana]}}}}\ngates: [{{{gate}, by: board}}]\n"
            ))
            .unwrap()
        };
        let records = [
            rec("OLD-1", "Live", ""),
            rec("OLD-2", "Live", "Replaces: OLD-1\n"),
        ];
        for gate in ["type: old, to: [Replaced]", "paths: [docs/old/OLD-1-x.md]"] {
            config.authority = Some(gated(gate));
            let (_, findings) = run(&config, &records);
            assert_eq!(
                findings[0].action_source.variant, "superseded-status-not-moved-gated",
                "{gate}"
            );
            assert!(findings[0].message.contains("board"), "{findings:?}");
        }
    }

    #[test]
    fn a_move_the_command_refuses_says_why_and_offers_none() {
        let records = [
            rec("OLD-1", "Live", ""),
            rec("OLD-2", "Replaced", "Replaces: OLD-1\n"),
        ];
        let (_, findings) = run(&two_fields(KEY, ""), &records);
        assert_eq!(findings[0].action_source.variant, CANNOT_MOVE);
        assert!(
            findings[0].message.contains("complete OLD-2 first"),
            "{findings:?}"
        );
    }

    #[test]
    fn a_replacement_that_is_no_longer_or_not_yet_accepted_leaves_the_old_record_standing() {
        for state in ["Draft", "Refused", "Dropped", "Unheard-of"] {
            let records = [
                rec("OLD-1", "Live", ""),
                rec("OLD-2", state, "Replaces: OLD-1\n"),
            ];
            let found = found(&two_fields(KEY, ""), &records);
            assert!(found.is_empty(), "{state}: {found:?}");
        }
    }

    #[test]
    fn a_superseded_replacement_still_replaced_the_accepted_record() {
        let records = [
            rec("OLD-1", "Live", "Replaced-by: OLD-2\n"),
            rec("OLD-2", "Replaced", "Replaces: OLD-1\nReplaced-by: OLD-3\n"),
            rec("OLD-3", "Live", "Replaces: OLD-2\n"),
        ];
        assert_eq!(
            found(&two_fields(KEY, ""), &records),
            [(NOT_MOVED, "OLD-1-x".to_string())]
        );
    }

    #[test]
    fn a_superseded_record_needs_a_replacement_that_was_accepted() {
        let config = two_fields(KEY, "");
        let complete = |state: &str| {
            [
                rec("OLD-1", "Replaced", "Replaced-by: OLD-2\n"),
                rec("OLD-2", state, "Replaces: OLD-1\n"),
            ]
        };
        for state in ["Live", "Dropped"] {
            assert!(found(&config, &complete(state)).is_empty(), "{state}");
        }
        for state in ["Draft", "Refused"] {
            assert_eq!(
                found(&config, &complete(state)),
                [(NO_REPLACEMENT, "OLD-1-x".to_string())],
                "{state}"
            );
        }
        let alone = [rec("OLD-1", "Replaced", "")];
        assert_eq!(
            found(&config, &alone),
            [(NO_REPLACEMENT, "OLD-1-x".to_string())]
        );
        let replaces_only = [
            rec("OLD-1", "Replaced", "Replaces: OLD-2\n"),
            rec("OLD-2", "Live", ""),
        ];
        assert_eq!(
            found(&config, &replaces_only),
            [
                (NO_REPLACEMENT, "OLD-1-x".to_string()),
                (CANNOT_MOVE, "OLD-2-x".to_string())
            ],
            "the record it replaced is no replacement"
        );
    }

    #[test]
    fn a_link_that_leads_nowhere_is_no_replacement_and_an_unreadable_one_is_not_blamed() {
        let config = two_fields(KEY, "");
        let missing = [rec("OLD-1", "Replaced", "Replaced-by: OLD-9\n")];
        assert_eq!(found(&config, &missing).len(), 1);
        let itself = [rec("OLD-1", "Replaced", "Replaced-by: OLD-1\n")];
        assert_eq!(found(&config, &itself).len(), 1);
        let standing = [rec("OLD-1", "Live", "Replaced-by: OLD-1\n")];
        assert!(
            found(&config, &standing).is_empty(),
            "nothing replaces itself"
        );
        let undeclared = [
            rec("OLD-1", "Replaced", "Replaced-by: OLD-2\n"),
            rec("OLD-2", "Unheard-of", "Replaces: OLD-1\n"),
        ];
        let (exec, findings) = run(&config, &undeclared);
        assert!(findings.is_empty(), "{findings:?}");
        let population = exec.population.unwrap();
        assert_eq!((population.eligible(), population.examined()), (2, 0));
    }

    #[test]
    fn a_chain_is_followed_to_its_end() {
        let config = two_fields(KEY, "");
        let chain = |last: &str| {
            [
                rec("OLD-1", "Replaced", "Replaced-by: OLD-2\n"),
                rec("OLD-2", "Replaced", "Replaces: OLD-1\nReplaced-by: OLD-3\n"),
                rec("OLD-3", last, "Replaces: OLD-2\n"),
            ]
        };
        assert!(found(&config, &chain("Live")).is_empty());
        assert_eq!(
            found(&config, &chain("Draft")),
            [
                (NO_REPLACEMENT, "OLD-1-x".to_string()),
                (NO_REPLACEMENT, "OLD-2-x".to_string())
            ]
        );
    }

    #[test]
    fn a_cycle_ends_and_has_no_replacement() {
        let config = two_fields(KEY, "");
        let cycle = |state: &str| {
            [
                rec("OLD-1", state, "Replaces: OLD-2\nReplaced-by: OLD-2\n"),
                rec("OLD-2", state, "Replaces: OLD-1\nReplaced-by: OLD-1\n"),
            ]
        };
        assert_eq!(found(&config, &cycle("Replaced")).len(), 2);
        assert_eq!(found(&config, &cycle("Live")).len(), 2);
        let two_way = [
            rec("OLD-1", "Replaced", "Swap: OLD-2\n"),
            rec("OLD-2", "Replaced", "Swap: OLD-1\n"),
        ];
        assert_eq!(found(&one_field(), &two_way).len(), 2);
    }

    #[test]
    fn a_two_way_field_reports_both_accepted_once_with_both_repairs() {
        let records = [
            rec("OLD-10", "Live", "Swap: OLD-9\n"),
            rec("OLD-9", "Live", "Swap: OLD-10\n"),
        ];
        let (_, findings) = run(&one_field(), &records);
        assert_eq!(
            found(&one_field(), &records),
            [(UNKNOWN_SIDE, "OLD-9-x".to_string())]
        );
        let message = &findings[0].message;
        for repair in [
            "If OLD-10 replaced OLD-9: `urzua supersede OLD-9 --with OLD-10`",
            "If OLD-9 replaced OLD-10: `urzua supersede OLD-10 --with OLD-9`",
        ] {
            assert!(message.contains(repair), "{message}");
        }
    }

    #[test]
    fn a_two_way_field_with_one_side_superseded_is_complete() {
        for other in ["Live", "Dropped"] {
            let records = [
                rec("OLD-1", "Replaced", "Swap: OLD-2\n"),
                rec("OLD-2", other, "Swap: OLD-1\n"),
            ];
            assert!(found(&one_field(), &records).is_empty(), "{other}");
        }
        for other in ["Draft", "Refused"] {
            let records = [
                rec("OLD-1", "Live", ""),
                rec("OLD-2", other, "Swap: OLD-1\n"),
            ];
            assert!(found(&one_field(), &records).is_empty(), "{other}");
        }
    }

    #[test]
    fn a_link_crosses_types_only_where_the_pair_allows_it() {
        let records = [
            rec("OLD-1", "Live", "Replaced-by: NEW-2\n"),
            rec("NEW-2", "Live", "Replaces: OLD-1\n"),
        ];
        assert_eq!(
            found(&two_fields(KEY, ""), &records),
            [(NOT_MOVED, "OLD-1-x".to_string())]
        );
        let one_sided = |old_link: &str, new_link: &str| {
            [
                rec("OLD-1", "Live", old_link),
                rec("NEW-2", "Live", new_link),
            ]
        };
        for (refused, records) in [
            (", cross_type: false", one_sided("", "Replaces: OLD-1\n")),
            (", types: [old]", one_sided("Replaced-by: NEW-2\n", "")),
            (", target_types: [new]", one_sided("", "Replaces: OLD-1\n")),
        ] {
            assert_eq!(found(&two_fields(KEY, ""), &records).len(), 1, "{refused}");
            assert!(
                found(&two_fields(KEY, refused), &records).is_empty(),
                "{refused}"
            );
        }
    }

    #[test]
    fn a_type_without_the_key_is_not_judged_and_runs_no_rule() {
        let config = two_fields("", "");
        let records = [
            rec("OLD-1", "Live", "Replaced-by: OLD-2\n"),
            rec("OLD-2", "Live", "Replaces: OLD-1\n"),
        ];
        let (exec, findings) = run(&config, &records);
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(exec.population.unwrap().eligible(), 0);
        let off = crate::config::RuleLevel::Off;
        assert_eq!(
            effective_level(&config, RULE_RELATION_SUPERSESSION_STATUS),
            off
        );
        assert_eq!(
            effective_level(&two_fields(KEY, ""), RULE_RELATION_SUPERSESSION_STATUS),
            crate::config::RuleLevel::Error
        );
    }

    #[test]
    fn a_superseded_status_that_is_also_a_success_is_not_read_as_accepted() {
        let config = crate::config::parse("schema_version: 2\nrecord_types:\n  old:\n    dir: docs/old\n    prefix: OLD\n    required_fields: [Status]\n    known_fields: [Swap]\n    relation_fields: {supersession: Swap}\n    statuses: {values: [Live, Replaced], success: [Live, Replaced], superseded: Replaced}\n").unwrap();
        let of = |n: &str, status: &str, link: &str| {
            record(
                &format!("docs/old/OLD-{n}-x.md"),
                "old",
                &format!("---\nStatus: {status}\nSwap: {link}\n---\n"),
            )
        };
        let records = [of("1", "Replaced", "OLD-2"), of("2", "Live", "OLD-1")];
        assert!(found(&config, &records).is_empty());
    }
}
