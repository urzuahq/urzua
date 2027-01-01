//! `check`'s compact form (`SPEC-2`, `MILE-321`): the same run as a
//! [`CheckReport`], with what an agent acts on first and the rest as counts.

use crate::report::{
    AsOf, BaselineInfo, CheckReport, DiffScope, Examined, Finding, FindingSeverity, NextAction,
    Notice, NoticeSeverity, PopulationUnit, Report, ReportStatus, RuleExecution, RuleStatus,
    ScopeInfo, ScopeSource,
};
use std::collections::BTreeMap;
use std::process::ExitCode;

const FULL_FORM: &str = "run the same command with `--form full`";

const UNREADABLE_IN_FULL: &str = "`rules_executed[].population.unreadable` in the full form";

/// Characters of a notice's message kept in the one example of its kind. A
/// notice may list every record it concerns, which the full form prints.
const EXAMPLE_MAX_CHARS: usize = 300;

/// The kind of every notice whose subject is a file, which would otherwise be
/// one kind a file.
const KIND_FILE: &str = "file";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct SeverityCounts {
    pub error: usize,
    pub warning: usize,
    pub info: usize,
}

impl SeverityCounts {
    fn of<'a>(findings: impl Iterator<Item = &'a Finding>) -> Self {
        let mut counts = Self::default();
        for finding in findings {
            match finding.severity {
                FindingSeverity::Error => counts.error += 1,
                FindingSeverity::Warning => counts.warning += 1,
                FindingSeverity::Info => counts.info += 1,
            }
        }
        counts
    }
}

#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct RuleCounts {
    pub ran: usize,
    pub not_applicable: usize,
    pub not_enabled: usize,
}

/// How many rules say, in their population, that they judged less than they
/// were handed. Counts of rules, never of candidates: the units differ.
#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct RuleGaps {
    pub unreadable: usize,
    /// Rules that ran and examined nothing.
    pub examined_nothing: usize,
    pub out_of_scope: usize,
    pub deferred_by_scope: usize,
    pub excused_lines: usize,
    pub no_heading_matched: usize,
}

/// The rule with the most candidates it could not read. Absent when every
/// rule could read what it was handed.
#[derive(Debug, serde::Serialize)]
pub struct Unreadable<'a> {
    pub rule: &'a str,
    pub unit: PopulationUnit,
    pub count: usize,
    pub see: &'static str,
}

#[derive(Debug, serde::Serialize)]
pub struct CompactScope<'a> {
    pub source: ScopeSource,
    pub base: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<&'a str>,
    pub include_untracked: bool,
    pub untracked_included: usize,
    pub record_type_count: usize,
    #[serde(flatten)]
    pub diff: Option<CompactDiff<'a>>,
}

#[derive(Debug, serde::Serialize)]
pub struct CompactDiff<'a> {
    pub changed_path_count: usize,
    pub dependent_count: usize,
    pub whole_corpus_reason: Option<&'a str>,
}

#[derive(Debug, serde::Serialize)]
pub struct CompactBaseline<'a> {
    #[serde(rename = "ref")]
    pub git_ref: &'a str,
    pub commit: &'a str,
    pub pre_existing: usize,
    pub introduced: usize,
}

/// The notices of one severity and kind: how many, and the first of them.
#[derive(Debug, serde::Serialize)]
pub struct NoticeKind<'a> {
    pub kind: &'a str,
    pub count: usize,
    pub severity: NoticeSeverity,
    pub subject: &'a str,
    pub message: String,
}

/// The findings stand before every part that grows with the repository, so a
/// reader that cuts the output short still has the ones that block.
#[derive(Debug, serde::Serialize)]
pub struct CompactCheckReport<'a> {
    pub status: ReportStatus,
    pub form: &'static str,
    pub full_form: &'static str,
    pub blocking: bool,
    /// How many of `findings`, from the first, block.
    pub blocking_findings: usize,
    /// The unwaived findings, which `findings` lists.
    pub finding_counts: SeverityCounts,
    pub waived_counts: SeverityCounts,
    pub files_examined: usize,
    pub examined: Examined,
    pub records_read_by_any_rule: usize,
    pub rules: RuleCounts,
    pub rule_gaps: RuleGaps,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<Unreadable<'a>>,
    pub rules_selected: Option<&'a [String]>,
    pub as_of: &'a AsOf,
    pub scope: CompactScope<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<CompactBaseline<'a>>,
    pub findings: Vec<&'a Finding>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<NoticeKind<'a>>,
    #[serde(skip)]
    full: &'a CheckReport,
}

impl<'a> CompactCheckReport<'a> {
    /// Every struct of the full report is taken apart with no `..`, here and in
    /// what this calls, so a field added to one does not compile until someone
    /// chooses what the compact form does with it (`SPEC-2` holds the table).
    pub fn of(full: &'a CheckReport) -> Self {
        let CheckReport {
            status,
            as_of,
            files_examined,
            examined,
            records_read_by_any_rule,
            rules_executed,
            rules_selected,
            scope,
            baseline,
            blocking,
            findings,
            notices,
            fail_on,
            form: _,
        } = full;
        let (waived, open): (Vec<&Finding>, Vec<&Finding>) =
            findings.iter().partition(|f| f.waived.is_some());
        let (mut findings, others): (Vec<&Finding>, Vec<&Finding>) =
            open.into_iter().partition(|f| f.blocks(*fail_on));
        let blocking_findings = findings.len();
        findings.extend(others);
        let (rules, rule_gaps, unreadable) = rule_counts(rules_executed);
        CompactCheckReport {
            status: *status,
            form: "compact",
            full_form: FULL_FORM,
            blocking: *blocking,
            blocking_findings,
            finding_counts: SeverityCounts::of(findings.iter().copied()),
            waived_counts: SeverityCounts::of(waived.into_iter()),
            files_examined: *files_examined,
            examined: *examined,
            records_read_by_any_rule: *records_read_by_any_rule,
            rules,
            rule_gaps,
            unreadable,
            rules_selected: rules_selected.as_deref(),
            as_of,
            scope: compact_scope(scope),
            baseline: baseline.as_ref().map(compact_baseline),
            findings,
            notices: by_kind(notices),
            full,
        }
    }
}

fn rule_counts(executions: &[RuleExecution]) -> (RuleCounts, RuleGaps, Option<Unreadable<'_>>) {
    let mut counts = RuleCounts::default();
    let mut gaps = RuleGaps::default();
    let mut worst: Option<Unreadable<'_>> = None;
    for execution in executions {
        // `check` turns the two lists of notes into notices.
        let RuleExecution {
            rule,
            population,
            status,
            examined_records: _,
            examined_paths: _,
            unread_markers: _,
            info_notes: _,
        } = execution;
        match status {
            RuleStatus::Ran => counts.ran += 1,
            RuleStatus::NotApplicable => counts.not_applicable += 1,
            RuleStatus::NotEnabled => counts.not_enabled += 1,
        }
        let Some(population) = population else {
            continue;
        };
        let gap = population.gaps();
        gaps.unreadable += usize::from(gap.unreadable > 0);
        gaps.examined_nothing += usize::from(gap.examined_nothing && *status == RuleStatus::Ran);
        gaps.out_of_scope += usize::from(gap.out_of_scope);
        gaps.deferred_by_scope += usize::from(gap.deferred_by_scope);
        gaps.excused_lines += usize::from(gap.excused_lines);
        gaps.no_heading_matched += usize::from(gap.no_heading_matched);
        if gap.unreadable > worst.as_ref().map_or(0, |w| w.count) {
            worst = Some(Unreadable {
                rule,
                unit: population.unit(),
                count: gap.unreadable,
                see: UNREADABLE_IN_FULL,
            });
        }
    }
    (counts, gaps, worst)
}

fn compact_scope(scope: &ScopeInfo) -> CompactScope<'_> {
    let ScopeInfo {
        source,
        base,
        record_types,
        include_untracked,
        untracked_included,
        diff,
        at,
    } = scope;
    CompactScope {
        source: *source,
        base: base.as_deref(),
        at: at.as_deref(),
        include_untracked: *include_untracked,
        untracked_included: *untracked_included,
        record_type_count: record_types.len(),
        diff: diff.as_ref().map(|diff| {
            let DiffScope {
                changed_paths,
                dependents,
                whole_corpus_reason,
            } = diff;
            CompactDiff {
                changed_path_count: changed_paths.len(),
                dependent_count: dependents.len(),
                whole_corpus_reason: whole_corpus_reason.as_deref(),
            }
        }),
    }
}

fn compact_baseline(baseline: &BaselineInfo) -> CompactBaseline<'_> {
    let BaselineInfo {
        git_ref,
        commit,
        pre_existing,
        pre_existing_records: _,
        introduced,
    } = baseline;
    CompactBaseline {
        git_ref,
        commit,
        pre_existing: *pre_existing,
        introduced: *introduced,
    }
}

/// Each kind where it first appears, warnings before the rest.
fn by_kind(notices: &[Notice]) -> Vec<NoticeKind<'_>> {
    let mut kinds: Vec<NoticeKind<'_>> = Vec::new();
    let mut at: BTreeMap<(&str, bool), usize> = BTreeMap::new();
    for notice in notices {
        let Notice {
            severity,
            subject,
            message,
            detail: _,
        } = notice;
        let kind = if subject.contains('/') {
            KIND_FILE
        } else {
            subject.as_str()
        };
        let warning = *severity == NoticeSeverity::Warning;
        let i = *at.entry((kind, warning)).or_insert_with(|| {
            kinds.push(NoticeKind {
                kind,
                count: 0,
                severity: *severity,
                subject,
                message: example(message),
            });
            kinds.len() - 1
        });
        kinds[i].count += 1;
    }
    kinds.sort_by_key(|k| k.severity != NoticeSeverity::Warning);
    kinds
}

fn example(message: &str) -> String {
    match message.char_indices().nth(EXAMPLE_MAX_CHARS) {
        Some((end, _)) => format!("{}…", &message[..end]),
        None => message.to_string(),
    }
}

impl Report for CompactCheckReport<'_> {
    fn notices(&self) -> &[Notice] {
        Report::notices(self.full)
    }
    fn exit_code(&self) -> ExitCode {
        Report::exit_code(self.full)
    }
    fn next_action(&self) -> Option<NextAction> {
        self.full.next_action()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{
        ActionKind, ActionSource, ActionTarget, AsOfSourceKind, DetailValue, Needs, Population,
        SuggestedAction,
    };
    use std::collections::BTreeSet;

    fn detail() -> Option<BTreeMap<String, DetailValue>> {
        Some(BTreeMap::from([(
            "key".to_string(),
            DetailValue::Text("value".to_string()),
        )]))
    }

    /// A report that serializes every field of every struct `check` prints.
    /// The literals name each field, so an added one does not compile here.
    fn every_field() -> CheckReport {
        CheckReport {
            status: ReportStatus::FindingsPresent,
            as_of: AsOf {
                date: "2027-01-01".to_string(),
                source: AsOfSourceKind::Clock,
            },
            files_examined: 1,
            examined: Examined {
                files: 1,
                name_ids: Some(1),
                attachments: Some(1),
            },
            records_read_by_any_rule: 1,
            rules_executed: vec![RuleExecution {
                rule: "field.quality".to_string(),
                population: Some(Population::with_every_field()),
                status: RuleStatus::Ran,
                examined_records: Vec::new(),
                examined_paths: Vec::new(),
                unread_markers: Vec::new(),
                info_notes: Vec::new(),
            }],
            rules_selected: Some(vec!["field.quality".to_string()]),
            scope: ScopeInfo {
                source: ScopeSource::GitDiff,
                base: Some("main".to_string()),
                record_types: vec!["adr".to_string()],
                include_untracked: false,
                untracked_included: 0,
                diff: Some(DiffScope {
                    changed_paths: vec!["a.md".to_string()],
                    dependents: vec!["b.md".to_string()],
                    whole_corpus_reason: Some("why".to_string()),
                }),
                at: Some("c".repeat(40)),
            },
            baseline: Some(BaselineInfo {
                git_ref: "main".to_string(),
                commit: "c".repeat(40),
                pre_existing: 1,
                pre_existing_records: vec!["a.md".to_string()],
                introduced: 1,
            }),
            blocking: false,
            findings: vec![Finding {
                rule: "field.quality".to_string(),
                severity: FindingSeverity::Error,
                file: "a.md".into(),
                line: Some(1),
                message: "message".to_string(),
                waived: Some("WAIVER-1".to_string()),
                declared_severity: None,
                suggested_action: Some(SuggestedAction {
                    kind: ActionKind::EditField,
                    op: None,
                    target: ActionTarget::default(),
                    value: None,
                }),
                detail: detail(),
                needs: Needs::resolved("owners", &["a".to_string()], &"c".repeat(40)),
                action_source: ActionSource::new("x"),
            }],
            notices: vec![Notice {
                severity: NoticeSeverity::Warning,
                subject: "subject".to_string(),
                message: "message".to_string(),
                detail: detail(),
            }],
            fail_on: Default::default(),
            form: Default::default(),
        }
    }

    /// The keys two levels down, and a population's own: below those a value is
    /// kept or dropped whole.
    fn paths(report: &serde_json::Value) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for (key, value) in report.as_object().unwrap() {
            let (at, inner) = match value.as_array().and_then(|a| a.first()) {
                Some(first) => (format!("{key}[]"), first),
                None => (key.clone(), value),
            };
            let Some(inner) = inner.as_object() else {
                out.insert(key.clone());
                continue;
            };
            for (sub, value) in inner {
                match value.as_object().filter(|_| sub == "population") {
                    Some(population) => {
                        out.extend(population.keys().map(|k| format!("{at}.population.{k}")))
                    }
                    None => {
                        out.insert(format!("{at}.{sub}"));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn spec_2_says_what_the_compact_form_does_with_every_field_of_the_full_one() {
        let spec = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../docs/specs/SPEC-2-urzua-check.md"),
        )
        .unwrap();
        let table = spec
            .split("| Field of the full form | Choice |")
            .nth(1)
            .expect("SPEC-2 has the table")
            .split("\n\n")
            .next()
            .unwrap();
        let declared: BTreeSet<String> = table
            .lines()
            .filter_map(|row| row.strip_prefix("| `")?.split('`').next())
            .map(str::to_string)
            .collect();
        for row in table.lines().filter(|r| r.starts_with("| `")) {
            let choice = row.split('|').nth(2).unwrap().trim();
            assert!(["kept", "counted", "pointed to"].contains(&choice), "{row}");
        }
        let printed = paths(&serde_json::to_value(every_field()).unwrap());
        assert_eq!(printed, declared);
    }
}
