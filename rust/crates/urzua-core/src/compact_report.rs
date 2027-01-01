//! `check`'s compact form (`SPEC-2`, `MILE-321`): the same run as a
//! [`CheckReport`], with what an agent acts on first and the rest as counts.

use crate::report::{
    AsOf, CheckReport, Examined, Finding, FindingSeverity, NextAction, Notice, NoticeSeverity,
    Report, ReportStatus, RuleStatus, ScopeSource,
};
use std::collections::BTreeMap;
use std::process::ExitCode;

const FULL_FORM: &str = "run the same command with `--form full`";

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

#[derive(Debug, serde::Serialize)]
pub struct CompactScope<'a> {
    pub source: ScopeSource,
    pub base: Option<&'a str>,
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
    pub rules_selected: Option<&'a [String]>,
    pub as_of: &'a AsOf,
    pub scope: CompactScope<'a>,
    pub findings: Vec<&'a Finding>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<NoticeKind<'a>>,
    #[serde(skip)]
    full: &'a CheckReport,
}

impl<'a> CompactCheckReport<'a> {
    pub fn of(full: &'a CheckReport) -> Self {
        let (waived, open): (Vec<&Finding>, Vec<&Finding>) =
            full.findings.iter().partition(|f| f.waived.is_some());
        let (mut findings, others): (Vec<&Finding>, Vec<&Finding>) =
            open.into_iter().partition(|f| f.blocks(full.fail_on));
        let blocking_findings = findings.len();
        findings.extend(others);
        CompactCheckReport {
            status: full.status,
            form: "compact",
            full_form: FULL_FORM,
            blocking: full.blocking,
            blocking_findings,
            finding_counts: SeverityCounts::of(findings.iter().copied()),
            waived_counts: SeverityCounts::of(waived.into_iter()),
            files_examined: full.files_examined,
            examined: full.examined,
            records_read_by_any_rule: full.records_read_by_any_rule,
            rules: rule_counts(full),
            rules_selected: full.rules_selected.as_deref(),
            as_of: &full.as_of,
            scope: CompactScope {
                source: full.scope.source,
                base: full.scope.base.as_deref(),
            },
            findings,
            notices: by_kind(&full.notices),
            full,
        }
    }
}

fn rule_counts(full: &CheckReport) -> RuleCounts {
    let mut counts = RuleCounts::default();
    for execution in &full.rules_executed {
        match execution.status {
            RuleStatus::Ran => counts.ran += 1,
            RuleStatus::NotApplicable => counts.not_applicable += 1,
            RuleStatus::NotEnabled => counts.not_enabled += 1,
        }
    }
    counts
}

/// Each kind where it first appears, warnings before the rest.
fn by_kind(notices: &[Notice]) -> Vec<NoticeKind<'_>> {
    let mut kinds: Vec<NoticeKind<'_>> = Vec::new();
    let mut at: BTreeMap<(&str, bool), usize> = BTreeMap::new();
    for notice in notices {
        let kind = if notice.subject.contains('/') {
            KIND_FILE
        } else {
            notice.subject.as_str()
        };
        let warning = notice.severity == NoticeSeverity::Warning;
        let i = *at.entry((kind, warning)).or_insert_with(|| {
            kinds.push(NoticeKind {
                kind,
                count: 0,
                severity: notice.severity,
                subject: &notice.subject,
                message: example(&notice.message),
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
