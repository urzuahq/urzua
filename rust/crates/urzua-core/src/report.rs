//! The output contract (SPEC-0001/0002): `status`, `filesExamined`,
//! `rulesExecuted` (with per-rule input population -- `rulesExecuted` alone
//! doesn't prove a rule examined anything), `scope`, `blocking`, `findings`.
//! Every command's report implements `Report` (ADR-0046) -- `urzua-cli`'s
//! `emit()` is the actual print, since printing is I/O and this crate stays
//! pure (this module only defines the data shapes and `exit_code()`).

use crate::placeholders::{MERGED_REASON, REPIN_REASON, SUPERSEDE_REASON};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

// Implements: ADR-87 (a finding at `info` is reported and counted, never blocking)
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingSeverity {
    Error,
    Warning,
    /// A finding at `level: info` (`ADR-87`): reported and counted, never
    /// trips `fail_on` and never sets `blocking`.
    Info,
}

impl FindingSeverity {
    /// This severity, raised to `floor` when it is lower.
    pub fn at_least(self, floor: FindingSeverity) -> FindingSeverity {
        match (floor, self) {
            (FindingSeverity::Error, _) => FindingSeverity::Error,
            (FindingSeverity::Warning, FindingSeverity::Info) => FindingSeverity::Warning,
            _ => self,
        }
    }

    /// Strictness, for choosing the higher of two: `Info` below `Warning`
    /// below `Error`.
    pub fn rank(self) -> u8 {
        match self {
            FindingSeverity::Info => 0,
            FindingSeverity::Warning => 1,
            FindingSeverity::Error => 2,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Finding {
    pub rule: String,
    pub severity: FindingSeverity,
    pub file: PathBuf,
    pub line: Option<usize>,
    pub message: String,
    /// The covering waiver record's id, if any (ADR-0011). A waived finding
    /// is still listed here -- never omitted -- only excluded from
    /// `blocking`/`status`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waived: Option<String>,
    /// The severity this finding's own field was declared at (`MILE-140`),
    /// for a rule that takes `field_levels`. `None` means the rule declared
    /// nothing for it and the gate applies the rule-level severity. Never
    /// serialized: the finding's `severity` already carries the outcome.
    #[serde(skip)]
    pub declared_severity: Option<FindingSeverity>,
    /// What to do about it (`ADR-73`): omitted when the finding's variant is
    /// declared exempt in the rule table, or when no action applies. Never
    /// `null`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_action: Option<SuggestedAction>,
    /// The values the rule computed, as separate fields a consumer reads
    /// without parsing `message` (milestone 414). Omitted when a rule has
    /// none; never `null`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<std::collections::BTreeMap<String, DetailValue>>,
    /// The group that must approve the change. Omitted, never `null`, when the
    /// finding names none or no commit holds the table the group is read from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<Needs>,
    /// What the rule knows that the declared action needs: the variant it is
    /// reporting and the target and value it computed. The rule table turns
    /// this into `suggested_action` (`rules::resolve_action`). Never
    /// serialized.
    #[serde(skip)]
    pub action_source: ActionSource,
    /// What the finding is about, where `message` does not say it: a value the
    /// message shortens, or a place it names that moves when lines are added
    /// above it. One entry per value the finding holds. Empty where `message`
    /// is enough. Never serialized; read by [`introduced`].
    #[serde(skip)]
    pub identity: Vec<Known>,
}

/// One entry of [`Finding::identity`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    what: String,
    /// The entry is old too where the copy before has this one instead.
    or: Option<String>,
}

impl From<String> for Known {
    fn from(what: String) -> Self {
        Known { what, or: None }
    }
}

impl Known {
    pub fn or(self, other: String) -> Self {
        Known {
            or: Some(other),
            ..self
        }
    }
}

/// Splits `now` into the findings that are not in `before` and those that are,
/// in that order. A finding is known by its rule, file and `identity` (its
/// message without one), never by its line, and equal ones are counted: where
/// `before` holds two of three equal findings, one is new. `edited` is the
/// lines the edit touched ([`edited_lines`]): it says which of the equal ones
/// is named as new, never how many are.
pub fn introduced<'a>(
    now: &[&'a Finding],
    before: &[&Finding],
    edited: &std::ops::Range<usize>,
) -> (Vec<&'a Finding>, Vec<&'a Finding>) {
    let mut left: std::collections::HashMap<_, usize> = std::collections::HashMap::new();
    for (f, (what, _)) in before
        .iter()
        .flat_map(|f| identities(f).map(move |k| (f, k)))
    {
        *left.entry((&f.rule, &f.file, what)).or_default() += 1;
    }
    let touched = |f: &Finding| f.line.is_some_and(|l| edited.contains(&l));
    let mut is_new = vec![false; now.len()];
    let mut order: Vec<usize> = (0..now.len()).collect();
    order.sort_by_key(|&i| touched(now[i]));
    for i in order {
        let f = now[i];
        for (what, or) in identities(f) {
            let mut take = |what: &'a str| match left.get_mut(&(&f.rule, &f.file, what)) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    true
                }
                _ => false,
            };
            is_new[i] |= !(take(what) || or.is_some_and(take));
        }
    }
    let (new, old): (Vec<_>, Vec<_>) = now.iter().zip(is_new).partition(|(_, new)| *new);
    let findings = |of: Vec<(&&'a Finding, bool)>| of.into_iter().map(|(f, _)| *f).collect();
    (findings(new), findings(old))
}

/// The 1-based lines of `now` between the lines it starts with and ends with in
/// common with `before`.
pub fn edited_lines(before: &str, now: &str) -> std::ops::Range<usize> {
    let (old, new): (Vec<&str>, Vec<&str>) = (before.lines().collect(), now.lines().collect());
    let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    start + 1..new.len() - end + 1
}

/// What `f` is known by, each with what may stand for it.
fn identities(f: &Finding) -> impl Iterator<Item = (&str, Option<&str>)> {
    let message = f.identity.is_empty().then_some((f.message.as_str(), None));
    let own = f
        .identity
        .iter()
        .map(|k| (k.what.as_str(), k.or.as_deref()));
    message.into_iter().chain(own)
}

/// Who must approve a change: a decider group, its logins, and the full id of
/// the commit the `authority` table was read from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Needs {
    pub group: String,
    pub logins: Vec<String>,
    pub resolved_at: String,
}

impl Needs {
    /// `None` when `resolved_at` is not a full commit id.
    pub fn resolved(group: &str, logins: &[String], resolved_at: &str) -> Option<Needs> {
        is_full_commit(resolved_at).then(|| Needs {
            group: group.to_string(),
            logins: logins.to_vec(),
            resolved_at: resolved_at.to_string(),
        })
    }
}

/// Whether `s` is a whole commit id, never a ref name or an abbreviation.
pub fn is_full_commit(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Finding {
    /// A finding with no line, no covering waiver, no declared field
    /// severity and no resolved action: what a rule knows when it reports.
    /// `action_source` is required so that no finding is built without
    /// naming its variant (`ADR-73`); the rule table resolves
    /// `suggested_action` from it later.
    pub fn new(
        rule: impl Into<String>,
        severity: FindingSeverity,
        file: impl Into<PathBuf>,
        action_source: ActionSource,
        message: impl Into<String>,
    ) -> Self {
        Finding {
            rule: rule.into(),
            severity,
            file: file.into(),
            line: None,
            message: message.into(),
            waived: None,
            declared_severity: None,
            suggested_action: None,
            detail: None,
            needs: None,
            action_source,
            identity: Vec::new(),
        }
    }

    /// What the finding is about, where its message does not say it in full
    /// (see the field).
    pub fn known_by<K: Into<Known>>(mut self, identity: impl IntoIterator<Item = K>) -> Self {
        self.identity = identity.into_iter().map(Into::into).collect();
        self
    }

    /// One computed value, carried in `detail` as its own field.
    pub fn with_detail(mut self, key: &str, value: impl Into<String>) -> Self {
        self.detail
            .get_or_insert_with(Default::default)
            .insert(key.to_string(), DetailValue::Text(value.into()));
        self
    }

    /// One computed list, carried in `detail` as its own field.
    pub fn with_detail_list(mut self, key: &str, values: Vec<String>) -> Self {
        self.detail
            .get_or_insert_with(Default::default)
            .insert(key.to_string(), DetailValue::List(values));
        self
    }

    /// The finding sits on this line of its file.
    pub fn at(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    /// The finding sits on this line when one is known.
    pub fn at_opt(mut self, line: Option<usize>) -> Self {
        self.line = line;
        self
    }

    /// The severity the finding's own field was declared at (`MILE-140`).
    pub fn declared(mut self, severity: FindingSeverity) -> Self {
        self.declared_severity = Some(severity);
        self
    }

    /// `declared`, when the rule declared one.
    pub fn declared_opt(mut self, severity: Option<FindingSeverity>) -> Self {
        self.declared_severity = severity;
        self
    }
}

/// The closed vocabulary of `suggested_action.kind` (`ADR-73`). Closed per
/// release and extensible across releases: a consumer treats a kind it does
/// not know as no machine-actionable guidance and reads `message`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionKind {
    EditField,
    EditSection,
    EditConfig,
    AddRecord,
    RunCommand,
}

impl ActionKind {
    pub const ALL: [ActionKind; 5] = [
        ActionKind::EditField,
        ActionKind::EditSection,
        ActionKind::EditConfig,
        ActionKind::AddRecord,
        ActionKind::RunCommand,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ActionKind::EditField => "edit-field",
            ActionKind::EditSection => "edit-section",
            ActionKind::EditConfig => "edit-config",
            ActionKind::AddRecord => "add-record",
            ActionKind::RunCommand => "run-command",
        }
    }

    /// The `op` values the kind accepts. Empty means the kind carries none.
    pub fn ops(self) -> &'static [ActionOp] {
        match self {
            ActionKind::EditField => &[
                ActionOp::Set,
                ActionOp::Remove,
                ActionOp::Append,
                ActionOp::Rename,
            ],
            ActionKind::EditSection => &[ActionOp::Add, ActionOp::Set, ActionOp::Remove],
            ActionKind::EditConfig => &[ActionOp::Set, ActionOp::Remove, ActionOp::Append],
            ActionKind::AddRecord | ActionKind::RunCommand => &[],
        }
    }
}

/// What an edit does (`ADR-73`): one word each, so the same finding object
/// never means both "fill in" and "remove".
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionOp {
    Set,
    Remove,
    Append,
    Rename,
    Add,
}

/// A computed `value` (`ADR-73`): a string, a list of strings or a boolean,
/// and nothing else.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(untagged)]
pub enum ActionValue {
    Text(String),
    List(Vec<String>),
    Flag(bool),
}

/// The flat `target` key vocabulary (`ADR-73`). A key that was not computed
/// is omitted, never `null`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ActionTarget {
    /// Repository-root-relative. May differ from the finding's own file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    /// The declared spelling.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Only where it differs from the finding's own line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// Path segments, never a dotted string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_path: Option<Vec<String>>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub record_type: Option<String>,
    /// Concrete, `argv[0]` is `urzua`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub argv: Option<Vec<String>>,
}

/// `Finding.suggested_action` (`ADR-73`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SuggestedAction {
    pub kind: ActionKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub op: Option<ActionOp>,
    pub target: ActionTarget,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<ActionValue>,
}

/// What a rule hands the rule table about one finding: the variant it is
/// (the unit the table declares an action or an exemption for) and the target
/// and value it computed. The kind and `op` are not here: they are declared
/// once per variant in `RULE_TABLE`, not at each construction site.
///
/// The default has an empty variant, which no rule declares: it is for a
/// finding that no rule produced (a test double).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionSource {
    pub variant: &'static str,
    pub target: ActionTarget,
    pub value: Option<ActionValue>,
}

impl ActionSource {
    pub fn new(variant: &'static str) -> Self {
        ActionSource {
            variant,
            ..Default::default()
        }
    }

    /// The edit belongs on a file other than the finding's own.
    pub fn file(mut self, file: impl Into<PathBuf>) -> Self {
        self.target.file = Some(file.into());
        self
    }

    pub fn field(mut self, field: impl Into<String>) -> Self {
        self.target.field = Some(field.into());
        self
    }

    pub fn section(mut self, section: impl Into<String>) -> Self {
        self.target.section = Some(section.into());
        self
    }

    pub fn line(mut self, line: usize) -> Self {
        self.target.line = Some(line);
        self
    }

    pub fn key_path<S: Into<String>>(mut self, path: impl IntoIterator<Item = S>) -> Self {
        self.target.key_path = Some(path.into_iter().map(Into::into).collect());
        self
    }

    pub fn record_type(mut self, record_type: impl Into<String>) -> Self {
        self.target.record_type = Some(record_type.into());
        self
    }

    pub fn argv<S: Into<String>>(mut self, argv: impl IntoIterator<Item = S>) -> Self {
        self.target.argv = Some(argv.into_iter().map(Into::into).collect());
        self
    }

    pub fn text(mut self, value: impl Into<String>) -> Self {
        self.value = Some(ActionValue::Text(value.into()));
        self
    }

    /// [`ActionSource::list`] when there is a list to carry.
    pub fn list_if<S: Into<String>>(self, value: Option<impl IntoIterator<Item = S>>) -> Self {
        match value {
            Some(list) => self.list(list),
            None => self,
        }
    }

    pub fn list<S: Into<String>>(mut self, value: impl IntoIterator<Item = S>) -> Self {
        self.value = Some(ActionValue::List(
            value.into_iter().map(Into::into).collect(),
        ));
        self
    }
}

/// One rule's execution record: not just "did it run" but what it was handed
/// and what it judged. A rule that ran over zero derived input and a rule that
/// ran cleanly over the whole corpus both report `rulesExecuted` unless the
/// population is tracked separately.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RuleExecution {
    pub rule: String,
    /// What this rule was handed and what it judged, in a stated unit.
    ///
    /// This replaces `records_examined` and `RuleScope`, which were one number
    /// and a hand-set label for what it counted. The number held three
    /// different denominators across the rule set -- 1041 of them over a
    /// 315-record corpus for `field.quality` -- because the unit was named
    /// beside it rather than carried with it (`BUG-40`), and the label went
    /// wrong twice on its own (`BUG-81`, `BUG-83`). A unit that travels with
    /// its count cannot be read as a different unit's.
    ///
    /// `None` only when the rule was not enabled, where `status` says so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub population: Option<Population>,
    /// ADR-7: a rule a repository did not turn on is reported as deliberately
    /// skipped, never omitted -- "off" and "ran clean" must stay
    /// distinguishable in the report.
    pub status: RuleStatus,
    /// The records this rule reached a verdict about, for the report's
    /// `records_read_by_any_rule`. Not serialized: it is an input to one
    /// top-level number, and per-rule it would be a third denominator beside
    /// the two the population already carries.
    ///
    /// Empty for `RecordType`, `Path` and `Claim` units -- a declaration, a
    /// filename and an external assertion are not records read.
    #[serde(skip)]
    pub examined_records: Vec<PathBuf>,
    /// The changed paths a `ChangedPath`-unit rule reached a verdict about, for
    /// the report's `examined.files` (`ADR-106` amendment of 2026-12-11): a
    /// diff that changes only a gated path was still examined. Not serialized.
    #[serde(skip)]
    pub examined_paths: Vec<PathBuf>,
    /// `file:line` of each marker line the rule could not read an id from and
    /// reported as a notice, not a finding (`unread_markers` undeclared). Not
    /// serialized: `check` turns it into one info notice.
    #[serde(skip)]
    pub unread_markers: Vec<String>,
    /// What the rule examined that its population's unit cannot show, each
    /// line one `info` notice under the rule's name (`SPEC-1`: a check that
    /// found nothing must be told from one that ran on nothing). Not serialized.
    #[serde(skip)]
    pub info_notes: Vec<String>,
}

impl RuleExecution {
    /// A rule that ran, over this population, reaching a verdict about
    /// these records.
    pub fn ran(
        rule: impl Into<String>,
        population: Population,
        examined_records: Vec<PathBuf>,
    ) -> Self {
        RuleExecution {
            rule: rule.into(),
            population: Some(population),
            status: RuleStatus::Ran,
            examined_records,
            examined_paths: Vec::new(),
            unread_markers: Vec::new(),
            info_notes: Vec::new(),
        }
    }

    /// This execution with the changed paths it judged.
    pub fn with_examined_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.examined_paths = paths;
        self
    }

    /// This execution with the marker lines it reported as a notice.
    pub fn with_unread_markers(mut self, lines: Vec<String>) -> Self {
        self.unread_markers = lines;
        self
    }

    /// This execution with lines `check` reports as `info` notices.
    pub fn with_info_notes(mut self, lines: Vec<String>) -> Self {
        self.info_notes = lines;
        self
    }

    /// A rule that did not apply: it was handed nothing it could judge.
    pub fn not_applicable(rule: impl Into<String>) -> Self {
        Self::unrun(rule, RuleStatus::NotApplicable)
    }

    /// A rule the repository did not turn on (`ADR-7`).
    pub fn not_enabled(rule: impl Into<String>) -> Self {
        Self::unrun(rule, RuleStatus::NotEnabled)
    }

    fn unrun(rule: impl Into<String>, status: RuleStatus) -> Self {
        RuleExecution {
            rule: rule.into(),
            population: None,
            status,
            examined_records: Vec::new(),
            examined_paths: Vec::new(),
            unread_markers: Vec::new(),
            info_notes: Vec::new(),
        }
    }
}

/// The number of distinct records some rule reached a verdict about.
///
/// A union, never a sum: `field.quality` contributing 1041 slots contributes
/// at most one record each, and populations in different units must never be
/// added. It is the one number that makes "you get what you declare"
/// (`ADR-53`) safe to say -- a run whose declared rules could read no record
/// exits 0 and says so here, rather than the gate inferring a verdict from a
/// count that meant something different for every rule.
pub fn records_read_by_any_rule(executed: &[RuleExecution]) -> usize {
    executed
        .iter()
        .filter(|e| e.status == RuleStatus::Ran)
        .flat_map(|e| e.examined_records.iter())
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// `records_read_by_any_rule`, restricted to a reported-on set.
///
/// Rules run over the whole corpus because a reference resolves against records
/// outside the scope (`BUG-67`). Counting those here would put this number on a
/// different denominator from the records `files_examined` counts in the same
/// report.
pub fn records_read_by_any_rule_within(
    executed: &[RuleExecution],
    in_scope: &std::collections::HashSet<&std::path::Path>,
) -> usize {
    executed
        .iter()
        .filter(|e| e.status == RuleStatus::Ran)
        .flat_map(|e| e.examined_records.iter())
        .filter(|p| in_scope.contains(p.as_path()))
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// What a rule's population is counted in. A number without its unit is how
/// `records_examined` came to mean records for one rule, configuration
/// declarations for another and `(record, field)` pairs for a third, all under
/// one name (`BUG-40`, `BUG-81`, `BUG-83`, `BUG-90`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PopulationUnit {
    /// One entry in `config.record_types`.
    RecordType,
    /// One tracked record-shaped path, judged without opening the file.
    Path,
    /// One loaded record; the verdict is about the file as a whole.
    Record,
    /// One `(record, field-name)` pair where the name is **declared by
    /// config** -- never "a field that happens to be present". The slot
    /// exists because the configuration says so, which is what lets an
    /// absent or unreadable one still be counted.
    Field,
    /// One closure assertion drawn from a declared `claim_paths` tree.
    Claim,
    /// One decision ID cited in a record's prose.
    Citation,
    /// One `(record, section)` pair where the section is **declared by
    /// config** (`sections.required`), so a section the record lacks is still
    /// counted.
    Section,
    /// One other rule's execution. The unit of a rule that judges the run
    /// rather than the corpus.
    Rule,
    /// One tracked file under a declared published path, read as text. The
    /// file is not a record: the rule judges what it cites.
    File,
    /// One path in the changed set of a `--base` run.
    ChangedPath,
    /// One fetched pull-request head ref under `refs/urzua/pr` (`ADR-93`): zero
    /// means nothing was fetched, which a clean run must not be mistaken for.
    PullRef,
    /// One entry of a declared header field's list (`MILE-186`, `ADR-75`
    /// clause 3): an id a record names without citing it as a reference. The
    /// entry exists because the record declares it, so an uncited or malformed
    /// one is still counted.
    FieldEntry,
    /// The configuration file itself, for a rule that judges how it was read.
    ConfigFile,
    /// One entry of a committed log a rule reads (`override.unreviewed`).
    Entry,
    /// One folder holding a tracked file in a `layout: folder` type's
    /// directory: a record folder, or one lacking the entry file (`ADR-111`).
    Folder,
    /// One attachment of a folder record: a tracked file in its folder other
    /// than the entry file (`ADR-111`).
    Attachment,
}

/// What a rule decided about one candidate it was handed.
///
/// There is no "not in the population" answer, deliberately: the candidate list
/// *is* the population, built before the rule runs. A rule that could reduce its
/// own denominator is the hand-maintained count this type replaces.
///
/// The variants below `Examined` all count as unexamined on the wire, where they
/// collapse into `eligible - examined`. They are separate here because the
/// reason a rule judged nothing decides what an adopter should do about it, and
/// those actions are opposite: `Absent` means wait, `Unreadable` means fix the
/// records, `OutOfScope` means fix the configuration. Collapsing them in the
/// code rather than at the wire is what left `MILE-106` with no way to tell a
/// fresh corpus from a misconfigured one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The rule reached a verdict about this candidate.
    Examined,
    /// The declared slot or section is not there. Legitimate and common on a
    /// corpus that has not adopted the convention yet.
    Absent,
    /// Present, and the rule could not read it -- a header that did not parse.
    /// The corpus is malformed, not incomplete.
    Unreadable,
    /// The record does not match the shape the configuration declared, so no
    /// amount of editing this record makes the rule apply: a filename yielding
    /// no identifier under the declared `prefix` is the case `BUG-61` found,
    /// where `init` wrote a prefix matching nothing and five rules silently
    /// examined zero records.
    ///
    /// The one state whose subject is the configuration rather than the corpus,
    /// and the reason a configurable engine needs this distinction at all --
    /// a linter with compiled-in rules cannot reach it.
    OutOfScope,
    /// The rule declares `scope: changed` (`ADR-90`) and the candidate's record
    /// is not in the diff's changed set (or there is no diff): the slot is
    /// there, the rule chose not to judge it. Counted apart from `OutOfScope`
    /// so `config.scope-matches-nothing`, which reads a configuration that
    /// reaches nothing, does not warn about a rule that was told to wait for a
    /// diff.
    DeferredByScope,
    /// The record's type declares `header_shape: none` and the rule reads a
    /// header (`ADR-50`). Counted in `out_of_scope` as before, and also apart,
    /// so `config.scope-matches-nothing` does not warn about a type the
    /// repository declared headerless on purpose.
    OutOfScopeNoHeader,
    /// The record's type is not one the rule's `types:` lists: the
    /// configuration chose not to have the rule judge it. Counted in
    /// `out_of_scope`, and also apart, so `config.scope-matches-nothing` does
    /// not warn about a deliberate narrowing.
    OutOfTypes,
    /// The record's file name yields no identity under the type's convention
    /// (`BUG-61`). Counted in `out_of_scope`, and also apart, because
    /// `filename.identity-pattern` reports each such file with its rename.
    OutOfScopeNoIdentity,
}

/// Run `body` over a population and report what it judged.
///
/// `eligible` is the candidate list's length, so it cannot drift from the
/// rule's own skips -- the list and the loop are one thing. Hand-writing a
/// parallel filter beside the loop is how `records_examined` came to hold
/// three different denominators (`BUG-40`).
pub fn census<T>(
    unit: PopulationUnit,
    candidates: Vec<T>,
    mut body: impl FnMut(&T) -> Outcome,
) -> Population {
    let eligible = candidates.len();
    let mut examined = 0;
    let mut out_of_scope = 0;
    let mut unreadable = 0;
    let mut deferred_by_scope = 0;
    let mut no_header = 0;
    let mut no_identity = 0;
    let mut out_of_types = 0;
    for candidate in &candidates {
        match body(candidate) {
            Outcome::Examined => examined += 1,
            Outcome::OutOfScope => out_of_scope += 1,
            Outcome::OutOfScopeNoHeader => {
                out_of_scope += 1;
                no_header += 1;
            }
            Outcome::OutOfScopeNoIdentity => {
                out_of_scope += 1;
                no_identity += 1;
            }
            Outcome::OutOfTypes => {
                out_of_scope += 1;
                out_of_types += 1;
            }
            Outcome::Unreadable => unreadable += 1,
            Outcome::DeferredByScope => deferred_by_scope += 1,
            Outcome::Absent => {}
        }
    }
    Population {
        no_header,
        no_identity,
        out_of_types,
        ..Population::build(
            unit,
            eligible,
            examined,
            (out_of_scope, unreadable, deferred_by_scope),
        )
    }
}

thread_local! {
    /// The records a running rule's `types:` excludes; `None` outside such a
    /// run. Set only by [`with_records_outside_types`].
    static OUTSIDE_TYPES: std::cell::RefCell<Option<std::collections::HashSet<PathBuf>>> =
        const { std::cell::RefCell::new(None) };
}

fn outside_types(path: &Path) -> bool {
    OUTSIDE_TYPES.with(|s| s.borrow().as_ref().is_some_and(|set| set.contains(path)))
}

/// Runs `f` with `excluded` as the records every [`census_records`] inside it
/// counts [`Outcome::OutOfTypes`]: the one place a rule's `types:` reaches
/// its population, so no rule carries its own filter. Rules run on one thread
/// and do not nest, so the set is restored, not stacked.
pub fn with_records_outside_types<R>(
    excluded: std::collections::HashSet<PathBuf>,
    f: impl FnOnce() -> R,
) -> R {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            OUTSIDE_TYPES.with(|s| *s.borrow_mut() = None);
        }
    }
    OUTSIDE_TYPES.with(|s| *s.borrow_mut() = Some(excluded));
    let _restore = Restore;
    f()
}

/// `census`, also reporting *which* records were judged.
///
/// `record_of` names the record a candidate belongs to, so a `Field` rule with
/// several slots per record still contributes that record once. The returned
/// list feeds `records_read_by_any_rule` and nothing else; it is derived from
/// the same pass that produces the population, so the two cannot disagree.
pub fn census_records<T>(
    unit: PopulationUnit,
    candidates: Vec<T>,
    record_of: impl Fn(&T) -> PathBuf,
    mut body: impl FnMut(&T) -> Outcome,
) -> (Population, Vec<PathBuf>) {
    // A `BTreeSet`, not a `Vec` clone-and-sort-at-the-end: for a `Field`-unit
    // rule, a candidate is a slot, not a record, so a record with many
    // declared fields would otherwise contribute one clone per examined slot
    // (up to `eligible`, routinely far larger than the record count --
    // `BUG-40`) before the same set collapses out of a single sort pass
    // (`BUG-122`). Inserting into the set as candidates are examined does the
    // same collapse incrementally, one path at a time.
    let mut examined_records: std::collections::BTreeSet<PathBuf> =
        std::collections::BTreeSet::new();
    let population = census(unit, candidates, |candidate| {
        // The body runs for a record outside the rule's `types:` too, so a
        // rule that gathers context across records reads exactly what it read
        // before; only the verdict on that record is set aside.
        let mut outcome = body(candidate);
        if outside_types(&record_of(candidate)) {
            outcome = Outcome::OutOfTypes;
        }
        if outcome == Outcome::Examined {
            examined_records.insert(record_of(candidate));
        }
        outcome
    });
    (population, examined_records.into_iter().collect())
}

/// `census` over changed paths, also reporting *which* paths were judged.
pub fn census_paths(
    candidates: Vec<&PathBuf>,
    mut body: impl FnMut(&PathBuf) -> Outcome,
) -> (Population, Vec<PathBuf>) {
    let mut examined = Vec::new();
    let population = census(PopulationUnit::ChangedPath, candidates, |path| {
        let outcome = body(path);
        if outcome == Outcome::Examined {
            examined.push((*path).clone());
        }
        outcome
    });
    (population, examined)
}

/// A rule's input population: what it was eligible to examine, and what it
/// judged. `eligible > examined` is the signal, not an accounting slip -- it
/// means the rule had something in front of it that it did not reach.
///
/// No public constructor. `of` is the only way in and it upholds
/// `examined <= eligible`, so the invariant cannot be written wrong rather
/// than being checked for afterwards.
///
/// The fields are **private**. Public fields would let any caller write
/// `Population { eligible: 2, examined: 5, .. }` and attach it to a
/// `RuleExecution`, which is the same bypass as having no constructor at all --
/// the invariant is only structural if there is no second way in.
///
/// ```compile_fail
/// use urzua_core::report::{Population, PopulationUnit};
/// let _ = Population { unit: PopulationUnit::Record, eligible: 2, examined: 5 };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Population {
    unit: PopulationUnit,
    eligible: usize,
    examined: usize,
    /// Candidates the *configuration* does not reach, as distinct from ones the
    /// corpus has not written yet. Always serialized, including as `0`: a
    /// diagnostic that appears only when non-zero cannot be told from one
    /// nothing computed.
    out_of_scope: usize,
    /// Present, but the header didn't parse (`Outcome::Unreadable`). Disclosed
    /// on its own so a rule's honesty about a malformed record never depends
    /// on a *different*, independently opt-in rule also being enabled to
    /// surface it (`ADR-53`, `BUG-125`, `ADR-63`).
    unreadable: usize,
    /// Candidates a rule that declares `scope: changed` (`ADR-90`) left
    /// unjudged because their record is not in the diff's changed set, or
    /// because there is no diff. Eligible and not examined, like every other
    /// unexamined candidate, but with its own cause: nothing about the
    /// configuration or the corpus is wrong. Serialized only when non-zero, so
    /// a rule that does not declare the option reports exactly what it did
    /// before; a consumer that does not know the field ignores it
    /// (`config.scope-matches-nothing` does not read it).
    #[serde(skip_serializing_if = "is_zero")]
    deferred_by_scope: usize,
    /// Lines a declared `ignore_marker` excused from a back-pointer rule
    /// (`ADR-80` amendment): a count of lines inside the examined candidates,
    /// not a kind of candidate. Serialized only when non-zero, so a
    /// configuration that declares no marker reports exactly what it did
    /// before.
    #[serde(skip_serializing_if = "is_zero")]
    excused_lines: usize,
    /// The headings `section.amendment-dated` matched against its
    /// `amendment_marker` inside the records it examined, `0` included: a
    /// marker that matches nothing leaves every decided record clean, which
    /// reads the same as a corpus with no amendment. Serialized only when the
    /// rule sets it, so no other rule's population changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    matched_headings: Option<usize>,
    /// The part of `out_of_scope` that is records of a `header_shape: none`
    /// type handed to a rule that reads a header. Not serialized: the JSON
    /// `out_of_scope` is unchanged.
    #[serde(skip)]
    no_header: usize,
    /// The part of `out_of_scope` whose file name yields no identity. Not
    /// serialized.
    #[serde(skip)]
    no_identity: usize,
    /// The part of `out_of_scope` whose record's type the rule's `types:` does
    /// not list. Serialized only when non-zero, so a configuration that
    /// declares no `types:` reports exactly what it did before.
    #[serde(skip_serializing_if = "is_zero")]
    out_of_types: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

impl Population {
    pub fn unit(&self) -> PopulationUnit {
        self.unit
    }

    pub fn eligible(&self) -> usize {
        self.eligible
    }

    pub fn examined(&self) -> usize {
        self.examined
    }

    /// How many candidates the configuration could not reach. Non-zero means
    /// the configuration does not match this corpus, which is a different
    /// problem from the corpus not having the content yet -- and the only one
    /// of the two an adopter fixes by editing config (`BUG-61`).
    pub fn out_of_scope(&self) -> usize {
        self.out_of_scope
    }

    /// How many candidates were present but unreadable (a header that didn't
    /// parse). See the field's own doc comment for why this is never folded
    /// into `examined`'s shortfall silently.
    pub fn unreadable(&self) -> usize {
        self.unreadable
    }

    /// How many candidates a `scope: changed` rule did not judge because their
    /// record is not in the diff's changed set (`ADR-90`).
    pub fn deferred_by_scope(&self) -> usize {
        self.deferred_by_scope
    }

    /// `out_of_scope` less the records of a type declared headerless and,
    /// when another rule already reports them, the records with no identity:
    /// the candidates the configuration fails to reach unreported.
    pub fn out_of_scope_unreported(&self, identity_reported: bool) -> usize {
        let identity = if identity_reported {
            self.no_identity
        } else {
            0
        };
        self.out_of_scope - self.no_header - identity - self.out_of_types
    }

    /// How many candidates the rule's `types:` left unjudged.
    pub fn out_of_types(&self) -> usize {
        self.out_of_types
    }

    /// How many lines a declared `ignore_marker` excused (`ADR-80` amendment).
    pub fn excused_lines(&self) -> usize {
        self.excused_lines
    }

    /// The headings the rule matched against its marker, when it counts them.
    pub fn matched_headings(&self) -> Option<usize> {
        self.matched_headings
    }

    /// This population with the headings the rule matched against its marker.
    pub fn with_matched_headings(mut self, matched: usize) -> Self {
        self.matched_headings = Some(matched);
        self
    }

    /// This population with the lines a declared `ignore_marker` excused.
    pub fn with_excused_lines(mut self, excused_lines: usize) -> Self {
        self.excused_lines = excused_lines;
        self
    }

    /// This population with `n` more candidates, present and not read because
    /// the run's path scope did not need them (`MILE-207`): eligible, counted
    /// as deferred, never examined.
    pub fn with_deferred_by_scope(mut self, n: usize) -> Self {
        self.eligible += n;
        self.deferred_by_scope += n;
        self
    }

    pub fn of(unit: PopulationUnit, eligible: usize, examined: usize) -> Self {
        Population::detailed(unit, eligible, examined, 0, 0)
    }

    /// `of`, naming every non-`Absent` reason a candidate went unexamined.
    pub fn detailed(
        unit: PopulationUnit,
        eligible: usize,
        examined: usize,
        out_of_scope: usize,
        unreadable: usize,
    ) -> Self {
        Population::build(unit, eligible, examined, (out_of_scope, unreadable, 0))
    }

    fn build(
        unit: PopulationUnit,
        eligible: usize,
        examined: usize,
        (out_of_scope, unreadable, deferred_by_scope): (usize, usize, usize),
    ) -> Self {
        // A real `assert!`, not `debug_assert!` (`BUG-113`): this runs once
        // per rule per invocation, not a hot-path cost worth trading away,
        // and a release build is exactly where this invariant silently
        // laundering into `eligible.max(examined)` below would be worst --
        // the shipped binary is what an adopter's CI actually runs.
        assert!(
            examined <= eligible,
            "{unit:?}: examined {examined} exceeds eligible {eligible}"
        );
        // Raise `eligible`, never lower `examined`. Clamping the other way
        // resolves a contradiction into `eligible == examined` -- "the rule
        // examined its whole population", the most reassuring wrong answer
        // available.
        Population {
            unit,
            eligible: eligible.max(examined),
            examined,
            out_of_scope,
            unreadable,
            deferred_by_scope,
            excused_lines: 0,
            matched_headings: None,
            no_header: 0,
            no_identity: 0,
            out_of_types: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleStatus {
    Ran,
    NotEnabled,
    /// Enabled, but the run cannot supply what the rule judges: a diff rule on a
    /// run with no `--base`. Distinct from `Ran` so a skipped gate is never read
    /// as a passed one, and from `NotEnabled` so the declaration is still seen.
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReportStatus {
    Ok,
    FindingsPresent,
    /// A zero selection, or discovery/parsing could not run at all. Never
    /// reported as `Ok` -- a check that examined nothing has told you
    /// nothing about the corpus.
    NotRun,
}

/// How the examined set was selected. A declared contract value (SPEC-0002),
/// not a rendering of whichever internal type happened to produce it -- a
/// `Debug` rendering makes an ordinary rename a silent contract change
/// (BUG-0025). Lives here rather than in `urzua-io` because the value is part
/// of the output contract, and `urzua-core` stays free of I/O (ADR-0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScopeSource {
    TrackedSweep,
    /// Explicit paths on argv, read as given (`BUG-24`) -- distinct from
    /// `TrackedSweep` because a path git does not track is still examined.
    Argv,
    /// Only the records changed against a base ref (`MILE-123`); the ref is
    /// reported in [`ScopeInfo::base`].
    GitDiff,
    /// One record's proposed content read from stdin (`check --stdin-path`,
    /// `MILE-191`); the record need not exist on disk.
    Stdin,
}

/// The drift a `drift_baseline` held out of the gate (`MILE-49`, `SPEC-2`).
/// Counts cover the records the run judged drift for: under a path or `--base`
/// scope, the records in scope.
#[derive(Debug, Clone, serde::Serialize)]
pub struct BaselineInfo {
    /// The ref as declared.
    #[serde(rename = "ref")]
    pub git_ref: String,
    /// The commit it resolved to.
    pub commit: String,
    /// Records whose every drifted locator was last changed at or before the
    /// baseline: reported here and not as findings.
    pub pre_existing: usize,
    /// The first records counted in `pre_existing`, by path.
    pub pre_existing_records: Vec<String>,
    /// Records with drift introduced since the baseline: the ones the rule reports.
    pub introduced: usize,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ScopeInfo {
    pub source: ScopeSource,
    /// The ref a `git-diff` run compared against, as the caller gave it;
    /// `null` for every other source -- a full sweep legitimately has none
    /// (SPEC-2).
    pub base: Option<String>,
    pub record_types: Vec<String>,
    /// Whether the configuration set `discovery.include_untracked` (`ADR-92`).
    /// Always present, so a consumer can tell the two corpora apart.
    pub include_untracked: bool,
    /// How many untracked records that option added to the run's files; `0`
    /// with the option off. Always present.
    pub untracked_included: usize,
    /// What a `git-diff` run examined and why; absent on every other source.
    #[serde(flatten)]
    pub diff: Option<DiffScope>,
    /// The full id of the commit a `stdin` run was judged against (`--at`,
    /// `MILE-399`); absent when it was judged against the work tree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// The shape of a `git-diff` run's examined set (`MILE-123`, SPEC-2): the
/// changed records plus every record that depends on a change. Reported so a
/// run that examined nothing, a run that examined a few records and a run
/// that examined the whole corpus can be told apart.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DiffScope {
    /// Every path git reports as differing from the merge base, deletions
    /// included; empty exactly when nothing changed.
    pub changed_paths: Vec<String>,
    /// Records pulled in only because they refer to a changed or deleted
    /// record, or cite changed or deleted evidence.
    pub dependents: Vec<String>,
    /// Why every record was examined, when one was (a configuration change);
    /// `null` otherwise.
    pub whole_corpus_reason: Option<String>,
}

/// The date every comparison in a run was made against, and where it came
/// from (`ADR-97`, amendment of 2026-11-08). Present in every report of a
/// command that compares dates.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct AsOf {
    /// `YYYY-MM-DD`, UTC.
    pub date: String,
    pub source: AsOfSourceKind,
}

/// `flag` when `--as-of` named the date, `clock` when the machine's UTC date
/// was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AsOfSourceKind {
    Flag,
    Clock,
}

/// The per-unit counts of what a `check` run examined. `files` is the only
/// unit `check` counts: every distinct file the run examined, the in-scope
/// records loaded and the changed paths a diff-scoped rule judged, each once
/// (`ADR-106` amendment of 2026-12-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Examined {
    pub files: usize,
    /// The examined records whose id was read from their name (`ADR-112`
    /// point 7), present only when a record type declares name ids, so a
    /// declaration that matched nothing reads as zero, not as absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_ids: Option<usize>,
    /// The attachments of the examined folder records (`ADR-111`), present
    /// only when a record type declares `layout: folder`, so a folder type
    /// with no attachment reads as zero, not as absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<usize>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CheckReport {
    pub status: ReportStatus,
    pub as_of: AsOf,
    pub files_examined: usize,
    /// What the run examined as one count per unit, under the unit names a
    /// consuming gate shares; `files` always equals `files_examined`
    /// (`ADR-106`).
    pub examined: Examined,
    /// How many records some rule actually reached a verdict about
    /// ([`records_read_by_any_rule`]); records only, never a changed path.
    /// `files_examined` counts the records read off disk and the changed paths
    /// a diff rule judged; this says which records were judged, and a gap
    /// between it and the records read is a run whose declared rules could not
    /// address the corpus (`BUG-61`). The verdict
    /// deliberately does not read it -- what gets checked is the adopter's call
    /// (`ADR-53`) -- but no reader takes `0` here for a clean corpus.
    pub records_read_by_any_rule: usize,
    pub rules_executed: Vec<RuleExecution>,
    /// The rule ids `--rules` restricted the run to, in the order given and
    /// without repeats; `null` on a run that was not restricted (`ADR-79`). A
    /// rule outside the selection is omitted from `rules_executed`, never
    /// listed as `not-enabled`, which would say the repository declined a
    /// policy it declared.
    pub rules_selected: Option<Vec<String>>,
    pub scope: ScopeInfo,
    /// What `embodiment.consistency`'s `drift_baseline` split (`MILE-49`); absent
    /// unless that option is declared and the rule ran.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<BaselineInfo>,
    /// True exactly when the run exits 1: an unwaived error, or under
    /// `fail_on: warning` an unwaived warning. A reader with no exit code (the
    /// MCP server's client) branches on it.
    pub blocking: bool,
    pub findings: Vec<Finding>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
    /// The exit threshold in force (`fail_on` / `--fail-on`). Never
    /// serialized: it moves the exit code, and `blocking` with it, and nothing
    /// else on stdout.
    #[serde(skip)]
    pub fail_on: crate::config::FailOn,
}

impl CheckReport {
    /// SPEC-0001's exit codes: 0 clean, 1 blocking findings, 2 could not run.
    /// Under `fail_on: warning` an unwaived warning also exits 1.
    /// Collapsing these is how "0 errors" comes to mean "never executed."
    pub fn exit_code(&self) -> i32 {
        match self.status {
            ReportStatus::NotRun => 2,
            _ if self.blocking => 1,
            _ if self.fail_on == crate::config::FailOn::Warning
                && self
                    .findings
                    .iter()
                    .any(|f| f.waived.is_none() && f.severity == FindingSeverity::Warning) =>
            {
                1
            }
            _ => 0,
        }
    }
}

/// `Info`/`Warning` only, deliberately -- no `Error` variant. A `Notice`
/// exists specifically so a non-fatal observation can never contradict the
/// exit code (ADR-0046); an `Error`-shaped `Notice` would be a way to write
/// that contradiction, so the type makes it unrepresentable instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoticeSeverity {
    Info,
    Warning,
}

/// A non-fatal, non-file-scoped observation about an otherwise-successful
/// run (e.g. an explicit `--by` diverging from the identity actually used).
/// Never affects a report's `exit_code()` -- that's `NoticeSeverity`'s job to
/// guarantee structurally. `subject` is populated from a `const &str` at
/// each call site, matching `Finding.rule`'s existing convention.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Notice {
    pub severity: NoticeSeverity,
    pub subject: String,
    pub message: String,
    /// Structured fields a reader can branch on without parsing `message`
    /// (for example the offending `key` and its `nearest` valid key). Omitted
    /// from the output when a notice carries none. Each value is a string or,
    /// where the field is a set, a list of strings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<std::collections::BTreeMap<String, DetailValue>>,
}

/// One value in a notice's `detail`: a string, or a list of strings.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(untagged)]
pub enum DetailValue {
    Text(String),
    List(Vec<String>),
}

impl Notice {
    /// A notice with no structured `detail`.
    pub fn new(
        severity: NoticeSeverity,
        subject: impl Into<String>,
        message: impl Into<String>,
    ) -> Notice {
        Notice {
            severity,
            subject: subject.into(),
            message: message.into(),
            detail: None,
        }
    }
}

/// Every command's report implements this (ADR-0046): `urzua-cli`'s
/// `emit()` is the shared print step, and an exit code that `notices()` can
/// never move.
pub trait Report: serde::Serialize {
    fn notices(&self) -> &[Notice];
    fn exit_code(&self) -> ExitCode;
    /// The one command worth running next, given the whole report (`MILE-72`).
    /// `check`, `fix`, `reverify`, `new`, `doctor`, `hooks` and a
    /// could-not-run with a known remedy derive one; every other report has none.
    fn next_action(&self) -> Option<NextAction> {
        None
    }
}

/// A report's top-level `next_action` and `next_action_reason` (`MILE-72`):
/// a runnable command and the counts that justify it. Every key is on every
/// command's output, `null` together when there is nothing better than
/// reading the findings. The command is held as its words and printed twice:
/// as `next_action_argv`, and joined and quoted for a POSIX shell as
/// `next_action`, so the two cannot disagree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextAction {
    pub argv: Vec<String>,
    pub reason: String,
    /// The placeholders in `argv` the caller must replace before running
    /// it, each a word written `<...>` (`next_action_inputs`). Empty when the
    /// command runs as printed.
    pub inputs: Vec<ActionInput>,
}

impl NextAction {
    /// A command that runs as printed.
    pub fn runs_as_printed<W: Into<String>>(
        argv: impl IntoIterator<Item = W>,
        reason: impl Into<String>,
    ) -> Self {
        NextAction {
            argv: argv.into_iter().map(Into::into).collect(),
            reason: reason.into(),
            inputs: Vec::new(),
        }
    }

    /// The command as one POSIX shell line: each word single-quoted when it
    /// must be, so a placeholder prints as `'<what>'`.
    pub fn command(&self) -> String {
        shell_command(&self.argv)
    }

    /// Declares the word of `argv` equal to `placeholder` (the last one, if
    /// it recurs) as an input the caller fills.
    pub fn with_input(mut self, placeholder: &str, flag: &str, means: &str) -> Self {
        let index = self
            .argv
            .iter()
            .rposition(|w| w == placeholder)
            .expect("an input's placeholder is a word of the command");
        self.inputs.push(ActionInput {
            placeholder: placeholder.to_string(),
            index,
            flag: flag.to_string(),
            means: means.to_string(),
        });
        self
    }
}

/// One value a `next_action` needs before it runs: the placeholder word, the
/// position in `next_action_argv` of the element that is exactly that word,
/// the flag it belongs to and what to put there.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ActionInput {
    pub placeholder: String,
    pub index: usize,
    pub flag: String,
    pub means: String,
}

/// The info notice naming the untracked records a run did not examine
/// (`ADR-92`); its `detail.records` lists them for `check`'s `next_action`.
pub const NOTICE_UNTRACKED_SKIPPED: &str = "discovery.untracked-skipped";

/// The `detail` key a drift notice carries when the clone is shallow; the
/// report's `next_action` is then `git fetch --unshallow`.
pub const DETAIL_SHALLOW: &str = "shallow";

/// `fix`'s notice naming the records whose pinned evidence changed; its
/// `detail.records` lists them for the report's `next_action`.
pub const NOTICE_PINNED_DRIFT: &str = "embodiment-drift-pinned";

/// The notice naming the records a command wrote with no revision row, because
/// they have no log and their type requires none.
pub const NOTICE_LOG_ABSENT: &str = "revision-log-absent";

/// `git add -- :/<path>...` for repository-relative paths: the `:/` pathspec
/// magic reads each from the repository root, so the printed command runs
/// from any directory of the working tree.
pub fn git_add<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut words = vec!["git".to_string(), "add".to_string(), "--".to_string()];
    words.extend(paths.into_iter().map(|p| format!(":/{p}")));
    words
}

/// `words` as one shell command line, each word quoted only when it must be.
pub fn shell_command<S: AsRef<str>>(words: &[S]) -> String {
    words
        .iter()
        .map(|w| shell_word(w.as_ref()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The apply form of a listing, as a `next_action` with its placeholder:
/// `--apply --ids <ids> --actor agent --reason <placeholder>` after `prefix`.
pub fn attested_apply(
    prefix: &[&str],
    ids: &[String],
    placeholder: &str,
    means: &str,
    reason: String,
) -> NextAction {
    let mut words: Vec<String> = prefix.iter().map(|w| w.to_string()).collect();
    words.extend(["--apply", "--ids"].map(String::from));
    words.push(ids.join(","));
    words.extend(["--actor", "agent", "--reason", placeholder].map(String::from));
    NextAction::runs_as_printed(words, reason).with_input(placeholder, "--reason", means)
}

/// The tools a finding's `run-command` action can lead to, in the order
/// `next_action` prefers them: the first one any unwaived blocking finding
/// offers wins, so a run with fix-able and index-able findings says
/// `urzua fix --apply ...`. A finding's `argv` selects its entry by prefix.
/// Every argv a rule offers runs as printed: an apply that needs a reason is
/// offered as its listing, whose report's `next_action` is the apply form.
/// `urzua refs refresh` is not here: no rule offers it as an action
/// (`ADR-73`: it needs the network and may not apply to a typo).
const NEXT_ACTION_ORDER: [(&[&str], &str); 6] = [
    (&["urzua", "fix", "--apply"], "repairs"),
    (
        &["urzua", "fix", "--rebaseline"],
        "lists the stale pins behind",
    ),
    (&["urzua", "reverify"], "lists the claims to renew behind"),
    (&["urzua", "index"], "regenerates the index for"),
    (&["urzua", "migrate"], "migrates the configuration for"),
    (&["urzua", "supersede"], "previews the supersession behind"),
];

/// A word of a command as a shell reads it back unchanged: bare when it is
/// made of safe characters, single-quoted otherwise.
fn shell_word(word: &str) -> String {
    let safe = !word.is_empty()
        && !word.starts_with('#')
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=:@+#,".contains(c));
    if safe {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// The runnable command that does everything the chosen tool's findings
/// offer: findings that each name `--ids <record>` take the union of the
/// records, in first-seen order, in the first finding's argv; any other
/// tool's first argv stands for the findings that carry the same one. `None`
/// when a record path holds a comma, which `--ids` could not carry.
fn union_command(argvs: &[&Vec<String>]) -> Option<Vec<String>> {
    let first = argvs.first()?;
    let Some(at) = first.iter().position(|w| w == "--ids") else {
        return Some(first.to_vec());
    };
    let mut ids: Vec<&str> = Vec::new();
    for argv in argvs {
        let at = argv.iter().position(|w| w == "--ids")?;
        let id = argv.get(at + 1)?.as_str();
        if id.is_empty() || id.contains(',') {
            return None;
        }
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let mut words = first.to_vec();
    *words.get_mut(at + 1)? = ids.join(",");
    Some(words)
}

/// `check`'s `next_action` (`MILE-72`): over the unwaived error and warning
/// findings (info and waived ones never count), the first tool in
/// [`NEXT_ACTION_ORDER`] that at least one of them offers as a `run-command`
/// `suggested_action`, as one runnable command built from those findings'
/// own `argv` (no placeholder, no flag the findings did not name). `None`
/// when no finding offers one, so a corpus whose blockers all need a human
/// reads as `null`.
pub fn next_action_for_findings(findings: &[Finding]) -> Option<NextAction> {
    let blocking: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.waived.is_none() && f.severity != FindingSeverity::Info)
        .collect();
    for (prefix, verb) in NEXT_ACTION_ORDER {
        let argvs: Vec<&Vec<String>> = blocking
            .iter()
            .filter_map(|f| f.suggested_action.as_ref())
            .filter(|a| a.kind == ActionKind::RunCommand)
            .filter_map(|a| a.target.argv.as_ref())
            .filter(|argv| {
                argv.iter()
                    .map(String::as_str)
                    .take(prefix.len())
                    .eq(prefix.iter().copied())
            })
            .collect();
        if argvs.is_empty() {
            continue;
        }
        let argv = union_command(&argvs)?;
        let served = if argv.iter().any(|w| w == "--ids") {
            argvs.len()
        } else {
            argvs.iter().filter(|a| ***a == argv).count()
        };
        let noun = if blocking.len() == 1 {
            "finding"
        } else {
            "findings"
        };
        return Some(NextAction::runs_as_printed(
            argv,
            format!("{verb} {served} of {} {noun}", blocking.len()),
        ));
    }
    None
}

/// `git add` of the untracked records a run did not examine (`ADR-92`): they
/// come first, since a finding about them cannot be reported until they are
/// staged.
fn stage_untracked(notices: &[Notice]) -> Option<NextAction> {
    let paths = notice_records(notices, NOTICE_UNTRACKED_SKIPPED)?;
    let words = git_add(paths.iter().map(String::as_str));
    Some(NextAction::runs_as_printed(
        words,
        format!(
            "stages {} this run did not examine",
            plural(paths.len(), "untracked record")
        ),
    ))
}

/// `git fetch --unshallow` when a notice says the clone is shallow: drift
/// read from truncated history cannot be trusted, so a clean result is not.
fn unshallow(notices: &[Notice]) -> Option<NextAction> {
    notices
        .iter()
        .any(|n| {
            n.detail
                .as_ref()
                .is_some_and(|d| d.contains_key(DETAIL_SHALLOW))
        })
        .then(|| {
            NextAction::runs_as_printed(
                ["git", "fetch", "--unshallow"],
                "fetches the full history that embodiment drift reads; a shallow clone hides drift",
            )
        })
}

/// The non-empty `detail.records` list of the notice with `subject`, with no
/// path holding a comma (`--ids` could not carry it).
fn notice_records<'a>(notices: &'a [Notice], subject: &str) -> Option<&'a Vec<String>> {
    let notice = notices.iter().find(|n| n.subject == subject)?;
    match notice.detail.as_ref()?.get("records") {
        Some(DetailValue::List(paths))
            if !paths.is_empty() && paths.iter().all(|p| !p.contains(',')) =>
        {
            Some(paths)
        }
        _ => None,
    }
}

fn plural(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

impl Report for CheckReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(CheckReport::exit_code(self) as u8)
    }
    fn next_action(&self) -> Option<NextAction> {
        if self.status == ReportStatus::NotRun {
            return None;
        }
        unmerged_next_action(&self.notices)
            .or_else(|| stage_untracked(&self.notices))
            .or_else(|| unshallow(&self.notices))
            .or_else(|| next_action_for_findings(&self.findings))
    }
}

/// The shared shape for every fatal "could not run at all" path -- collapses
/// what were three different patterns (`report_could_not_run`,
/// `report_fix_could_not_run`, and several bare `eprintln!`s with nothing on
/// stdout) onto one. `error` carries the actual fatal message directly, not
/// as a `Notice` -- a `Notice` exists to never affect the exit code, and this
/// message is the reason for it, so stretching `Notice` to cover it would be
/// the wrong fit (the same reasoning that keeps the panic hook outside
/// `Notice` too).
#[derive(Debug, Clone, serde::Serialize)]
pub struct CouldNotRun {
    pub status: ReportStatus,
    pub error: String,
    #[serde(rename = "error_kinds", serialize_with = "error_kinds")]
    pub error_kind: FailureKind,
    /// Present when the config's `schema_version` is outside the window this
    /// build reads (`ADR-77`): the same facts `error` states, as data an agent
    /// can branch on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema_version_error: Option<crate::schema_version::SchemaVersionError>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
    /// The command that removes the cause, when one does; serialized as the
    /// report's `next_action`.
    #[serde(skip)]
    pub next: Option<NextAction>,
}

impl CouldNotRun {
    /// The command that gets past this refusal, for `next_action`.
    pub fn with_next_action<W: Into<String>>(
        mut self,
        argv: impl IntoIterator<Item = W>,
        reason: impl Into<String>,
    ) -> Self {
        self.next = Some(NextAction::runs_as_printed(argv, reason));
        self
    }

    /// A could-not-run of a stated kind.
    pub fn new(kind: FailureKind, message: impl Into<String>) -> Self {
        Self::from_failure(Failure::of(kind, message))
    }

    /// From a failure, which already carries its kind.
    pub fn from_failure(error: Failure) -> Self {
        let Failure {
            message,
            kind,
            schema_version,
            next,
        } = error;
        CouldNotRun {
            status: ReportStatus::NotRun,
            error: message,
            error_kind: kind,
            schema_version_error: schema_version.map(|boxed| *boxed),
            notices: Vec::new(),
            next: next.map(|boxed| *boxed),
        }
    }
}

/// Why a command could not run, as the published agent CLI contract defines
/// the four kinds: the one entry of the report's `error_kinds`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FailureKind {
    /// The arguments were wrong.
    Usage,
    /// The configuration could not be loaded or is invalid.
    Config,
    /// Something outside the tool is missing: a repository, a program, a file.
    Environment,
    /// The tool itself failed.
    Internal,
}

/// The contract's `error_kinds` is a list of every kind that applies; urzua
/// refuses at the first cause it meets, so the list always holds one.
pub fn error_kinds<S: serde::Serializer>(kind: &FailureKind, s: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&[kind], s)
}

/// `error_kinds` for a report that carries a kind only when it is `not-run`;
/// the field is skipped when `None`.
pub fn optional_error_kinds<S: serde::Serializer>(
    kind: &Option<FailureKind>,
    s: S,
) -> Result<S::Ok, S::Error> {
    match kind {
        Some(kind) => error_kinds(kind, s),
        None => s.serialize_none(),
    }
}

/// Why a command could not run: a message, and the structured form of the
/// cause when it has one, with its kind; the config loader is the one source
/// of the structured part (`ADR-77`).
#[derive(Debug, Clone)]
pub struct Failure {
    pub message: String,
    /// Stated where the refusal is made: there is no conversion from a bare
    /// message, so a failure without a kind does not compile.
    pub kind: FailureKind,
    /// Boxed so a `Result<_, Failure>` stays small on the success path.
    pub schema_version: Option<Box<crate::schema_version::SchemaVersionError>>,
    /// The command that removes the cause, when one does.
    pub next: Option<Box<NextAction>>,
}

impl Failure {
    /// A failure whose cause `next` removes.
    pub fn with_next(kind: FailureKind, message: impl Into<String>, next: NextAction) -> Self {
        Failure {
            message: message.into(),
            kind,
            schema_version: None,
            next: Some(Box::new(next)),
        }
    }
}

impl Failure {
    pub fn usage(message: impl Into<String>) -> Self {
        Self::of(FailureKind::Usage, message)
    }
    pub fn config(message: impl Into<String>) -> Self {
        Self::of(FailureKind::Config, message)
    }
    pub fn environment(message: impl Into<String>) -> Self {
        Self::of(FailureKind::Environment, message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::of(FailureKind::Internal, message)
    }

    /// A failure whose kind is known where it arises.
    pub fn of(kind: FailureKind, message: impl Into<String>) -> Self {
        Failure {
            message: message.into(),
            kind,
            schema_version: None,
            next: None,
        }
    }
}

/// Names the kind of an error as it becomes a `Failure`, at the place the
/// refusal is made.
pub trait FailingAs<T> {
    fn failing(self, kind: FailureKind) -> Result<T, Failure>;
}

impl<T, E: std::fmt::Display> FailingAs<T> for Result<T, E> {
    fn failing(self, kind: FailureKind) -> Result<T, Failure> {
        self.map_err(|e| Failure::of(kind, e.to_string()))
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl Report for CouldNotRun {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(2)
    }
    fn next_action(&self) -> Option<NextAction> {
        self.next.clone()
    }
}

/// `urzua explain`'s report (SPEC-0013): a read-only query, so its status
/// axis is `Ok | NotRun` only -- no `blocking`/`FindingsPresent` concept
/// exists for a query that doesn't validate anything.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExplainReport {
    pub status: ReportStatus,
    pub path: String,
    pub governing_records: Vec<crate::graph::GoverningRecord>,
    /// The resolved span of `path#scope` and its pin, when the argument names
    /// a scope (`ADR-74` point 7): the authoring route for a scoped pin.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<ScopeExplanation>,
    /// The files a directory or glob argument covers and the pin over them
    /// (`BUG-176`), when the config accepts that kind of locator.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coverage: Option<CoverageExplanation>,
    /// The record's id, when `path` is a record file or the argument was a
    /// record id and a record type declares name ids: `PREFIX-N`, or
    /// `PREFIX-name` for a name id (`ADR-112`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_id: Option<String>,
    /// Every test or proof that cites the record, when `path` is a record
    /// file or the argument was a record id (`MILE-378`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidenced_by: Option<Vec<crate::rules::EvidenceEntry>>,
    /// The records read to answer, as `check` reports a rule's population
    /// (`BUG-169`): an empty answer from an unread corpus is not the same as
    /// an empty answer from a read one.
    pub population: Population,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

/// What `urzua explain <directory-or-glob>` resolved (`BUG-176`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct CoverageExplanation {
    /// `directory` or `glob`.
    pub kind: String,
    /// The tracked files the locator covers, sorted: what the pin hashes.
    pub files: Vec<String>,
    /// The hash over the sorted (path, file content hash) list.
    pub sha256: String,
    /// The locator to paste into `Realized-by`; absent when the config does not
    /// let this kind carry a pin (`pinnable`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
}

/// What `urzua explain <path>#<scope>` resolved.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ScopeExplanation {
    pub scope: String,
    /// The resolver that found the symbol; absent for a line range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolver: Option<String>,
    pub start: usize,
    pub end: usize,
    /// The pinned bytes: the span's lines, normalised as hashed.
    pub text: String,
    pub sha256: String,
    /// The locator to paste into `Realized-by`.
    pub pin: String,
}

impl Report for ExplainReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(0)
    }
}

/// `urzua graph`'s report (SPEC-0013) -- same `Ok`-only status axis as
/// `ExplainReport`, for the same reason.
#[derive(Debug, Clone, serde::Serialize)]
pub struct GraphReport {
    pub status: ReportStatus,
    pub edges: Vec<crate::graph::GraphEdge>,
    /// See [`ExplainReport::population`].
    pub population: Population,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

impl Report for GraphReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(0)
    }
}

/// The revision a read was made at (`--ref`) and the commit it resolved to.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReadAt {
    pub rev: String,
    pub commit: String,
}

/// `urzua roadmap`'s report (`ADR-82`): the computed order of work, read-only
/// like `GraphReport`. The roadmap's own notes carry what could not be read;
/// the exit code is 0 whenever it could be computed.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RoadmapReport {
    pub status: ReportStatus,
    pub roadmap: crate::rules::Roadmap,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_at: Option<ReadAt>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

impl Report for RoadmapReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(0)
    }
}

/// One header field of an exported record, in file order. A list entry, not a
/// map entry: a repeated key is a defect `check` reports, and a map would
/// hide it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportedField {
    pub name: String,
    pub value: String,
    pub line: usize,
}

/// One record in `urzua export --format json` (SPEC-1, "Output contract").
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportedRecord {
    /// The configured type name (e.g. `milestone`).
    #[serde(rename = "type")]
    pub record_type: String,
    pub path: PathBuf,
    /// The display identifier from the filename (e.g. `MILE-115`); `null` when
    /// the filename carries none under the type's prefix.
    pub id: Option<String>,
    /// The `Stable-Id` header value; `null` when the record has none.
    pub stable_id: Option<String>,
    /// `false` when the header could not be parsed, so an empty `header` means
    /// "unreadable", not "no fields".
    pub header_readable: bool,
    pub header: Vec<ExportedField>,
    /// The file's complete text, unmodified, header included. No record type
    /// declares sections yet (`MILE-98`), so this is the one body field. Absent
    /// when the export was asked to leave the text out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_text: Option<String>,
    /// The record's sections, for a type that declares `sections`; `null` (not
    /// absent) for a type that declares none, so "no declaration" differs from
    /// "declared, none present" (`[]`).
    pub sections: Option<Vec<ExportedSectionEntry>>,
    /// Text between the header and the first section; `null` as `sections`.
    pub preamble: Option<String>,
    /// Every test or proof that cites the record (`MILE-378`): its
    /// `Realized-by` locators at a declared tier and the `Verifies:` comments
    /// under `test_paths` that name it. `[]` when nothing cites it.
    pub evidenced_by: Vec<crate::rules::EvidenceEntry>,
    /// What a view of the record needs: title, fields, state, waits, parent and
    /// children, references, link.
    #[serde(flatten)]
    pub view: crate::view_model::RecordView,
}

/// One section in `urzua export --format json` (SPEC-1, "Export contract").
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportedSectionEntry {
    /// The declared section name; an alias resolves to the name it satisfies.
    pub name: String,
    /// The heading text as written.
    pub heading: String,
    /// 1-based file line of the heading.
    pub line: usize,
    pub end_line: usize,
    /// The lines after the heading through `end_line`. Absent when the export
    /// was asked to leave text out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Checkbox lines (`- [x]`) in the section that are ticked.
    pub ticked: usize,
    /// Checkbox lines (`- [ ]`) in the section that are not.
    pub unticked: usize,
    /// For the section the type declares as its checklist
    /// (`statuses.delivery.items`): each item as the delivery rule reads it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<ChecklistItem>>,
}

/// One item of a declared checklist section, as the delivery rule judges it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ChecklistItem {
    pub n: usize,
    /// 1-based file line of the item.
    pub line: usize,
    pub text: String,
    /// Its evidence resolves.
    pub resolved: bool,
    /// The evidence locators it names, as written; `null` for an item with no
    /// evidence clause.
    pub evidence: Option<String>,
    /// It is excused by a waiver while it does not resolve.
    pub waived: bool,
}

/// What the export read, and when: the commit and branch of the repository,
/// whether any record file or the configuration file differs from the commit,
/// and the time.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReadStamp {
    /// The commit the working tree is on; `null` outside a repository with one.
    pub commit: Option<String>,
    /// The branch; `null` on a detached head.
    pub branch: Option<String>,
    /// Any record file has uncommitted changes (modified, staged, or new and
    /// not committed). The records read are the working tree's.
    pub uncommitted_record_changes: bool,
    /// The configuration file has uncommitted changes (modified, staged, or
    /// new and not committed). The configuration read is the working tree's.
    /// `null` when the file cannot be placed inside the repository or git
    /// cannot be asked.
    pub uncommitted_config_changes: Option<bool>,
    /// UTC, `YYYY-MM-DDTHH:MM:SSZ`, to the second.
    pub time: String,
}

/// How many records `export` emitted for one configured type; a type with
/// none is listed with `0`, so "empty" and "not configured" differ.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportTypeCount {
    #[serde(rename = "type")]
    pub record_type: String,
    pub dir: String,
    pub records: usize,
}

/// `urzua export --format json`'s report (SPEC-1): read-only, `Ok`-only
/// status axis like `GraphReport`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportReport {
    pub status: ReportStatus,
    pub record_count: usize,
    pub types: Vec<ExportTypeCount>,
    /// What each type means to a view of the records: whether it is work, the
    /// field it declares as containment, the fields with declared values.
    pub type_roles: std::collections::BTreeMap<String, crate::view_model::TypeRole>,
    pub read: ReadStamp,
    pub records: Vec<ExportedRecord>,
    /// The computed roadmap (`ADR-82`), present only when `roadmap.pairs` is
    /// declared: a repository that has not opted in sees no new key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roadmap: Option<crate::rules::Roadmap>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

impl Report for ExportReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(0)
    }
}

/// `urzua new`'s report (SPEC-0012).
#[derive(Debug, Clone, serde::Serialize)]
pub struct NewReport {
    pub status: ReportStatus,
    /// Whether the record must be staged before `check` examines it
    /// (`discovery.include_untracked` off, `ADR-92`): the `next_action`.
    #[serde(skip)]
    pub stage: bool,
    pub path: PathBuf,
    /// `null` for a type whose id is the record's name (`ADR-112`).
    pub display_number: Option<u32>,
    /// The name id written, and whether it was given or derived from the
    /// title (`ADR-112` point 6); absent for a numbered type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<NewName>,
    /// `null` when the type's closed field set does not declare `Stable-Id`, so
    /// none was written (`BUG-182`).
    pub stable_id: Option<String>,
    /// What the numbering consulted beyond the working tree (`ADR-93` clause 6).
    pub pull_refs: PullRefsReport,
    /// Every number numbering passed over and why, one entry per number and
    /// reason (`ADR-93`, Amendment of 2026-11-07). Always present; empty when
    /// nothing was skipped.
    pub skipped: Vec<SkippedReason>,
    /// The header fields written without a value of their own, which the
    /// author still has to fill. Always present; empty when `new`
    /// filled every field it wrote.
    pub to_fill: Vec<crate::new_record::FieldToFill>,
    /// The header fields `new` started at the first option of the template's
    /// line for them: starting values the author may change.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub option_defaults: Vec<crate::new_record::OptionDefault>,
    /// Where the status `new` wrote came from; `null` when the type
    /// declares no `statuses`.
    pub status_from: Option<crate::new_record::StatusFrom>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

/// The name id `urzua new` wrote (`ADR-112` point 6).
#[derive(Debug, Clone, serde::Serialize)]
pub struct NewName {
    pub id: String,
    pub source: NameSource,
}

/// Whether a name id was passed with `--name` or derived from the title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NameSource {
    Given,
    Derived,
}

/// How a `urzua waive` run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WaiveStatus {
    /// It ran: a preview, or every draft written.
    Ok,
    /// An `--apply` wrote some drafts and then failed (exit 1), as `fix` does.
    PartialFailure,
    /// It could not run, or an `--apply` failed before writing any draft (exit 2).
    NotRun,
}

/// `urzua waive --from-report`'s report (`ADR-91` point 12, `SPEC-25`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct WaiveReport {
    pub status: WaiveStatus,
    /// `dry-run` or `apply`.
    pub mode: &'static str,
    /// The value each draft's `Reason` holds.
    pub pending_value: String,
    pub pending_source: crate::waive::PendingSource,
    pub drafts: Vec<WaiveDraft>,
    pub skipped: Vec<crate::waive::Skipped>,
    pub unmatched_filters: Vec<crate::waive::UnmatchedFilter>,
    /// Why an `--apply` stopped before writing every draft (`status` is then
    /// `partial-failure`, or `not-run` when none was written); `drafts[].written`
    /// says which were written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Present exactly when `status` is `not-run` and `error` is set.
    #[serde(
        rename = "error_kinds",
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_error_kinds"
    )]
    pub error_kind: Option<FailureKind>,
    /// What the run said beyond its drafts: the identity it used in place of
    /// `--by`, and what numbering reported (a failed pull-request fetch, a
    /// missing directory). The same text is on stderr; stderr is not the
    /// contract (`ADR-46`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

/// One waiver the command drafts (or wrote), for one rule in one file.
#[derive(Debug, Clone, serde::Serialize)]
pub struct WaiveDraft {
    /// The record's path: the number it would take now, in a dry run.
    pub path: PathBuf,
    /// `null` in a dry run: the id is minted when the record is written, and
    /// stays `null` for a draft that was not written.
    pub stable_id: Option<String>,
    pub rule: String,
    pub scope: String,
    /// The finding variant the draft's `Variant` names; absent when the draft
    /// names none (the waiver type does not admit the field).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// The key path the draft's `Key-path` names, as path segments; absent when
    /// the finding has none or the type does not admit the field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_path: Option<Vec<String>>,
    pub findings: WaiveFindings,
    pub written: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct WaiveFindings {
    pub count: usize,
    pub lines: Vec<String>,
}

impl Report for WaiveReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    /// 0 when it ran, 1 after a partial write, 2 when nothing could be written.
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(match self.status {
            WaiveStatus::Ok => 0,
            WaiveStatus::PartialFailure => 1,
            WaiveStatus::NotRun => 2,
        })
    }
}

/// One reason a number was skipped: `open-pr <ref>` (held by a ref under
/// `refs/urzua/pr`), `worktree <path>` (held in a sibling worktree) or `local`
/// (held by a local branch or remote-tracking ref).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SkippedReason {
    pub number: u32,
    pub reason: String,
}

/// The pull-request refs and sibling worktrees `urzua new` consulted
/// (`ADR-93` clause 6, `SPEC-12`). Always present, so a run that did not fetch
/// says why instead of being silent.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PullRefsReport {
    /// Whether this run fetched pull-request head refs.
    pub fetched: bool,
    /// Why it did not: `disabled` (`new.check_open_prs` is off), `offline` (the
    /// remote is missing or the fetch failed) or `timeout`; `null` when it did.
    pub reason: Option<String>,
    /// The remote fetched from; `null` when the option is off.
    pub remote: Option<String>,
    /// How many refs under `refs/urzua/pr` were read, fetched now or earlier.
    pub refs: usize,
    /// How many other worktrees of this repository were read.
    pub worktrees_scanned: usize,
    /// The numbers numbering skipped, with the refs or worktrees holding each.
    pub skipped_numbers: Vec<SkippedNumber>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SkippedNumber {
    pub number: u32,
    pub held_by: Vec<String>,
}

impl Report for NewReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(0)
    }
    fn next_action(&self) -> Option<NextAction> {
        let path = self.path.display().to_string();
        let names = |required: bool| -> Vec<String> {
            self.to_fill
                .iter()
                .filter(|f| f.required == required)
                .map(|f| match &f.if_empty {
                    Some(meaning) => format!("{} ({meaning})", f.field),
                    None => f.field.clone(),
                })
                .collect()
        };
        let (required, optional) = (names(true), names(false));
        let mut parts = Vec::new();
        if !required.is_empty() {
            parts.push(format!("fill the required {}", required.join(", ")));
        }
        if !optional.is_empty() {
            parts.push(format!(
                "the optional {} may stay empty",
                optional.join(", ")
            ));
        }
        let fields = parts.join("; ");
        let fill = if fields.is_empty() {
            String::new()
        } else {
            format!("; then {fields} (listed in to_fill), and run urzua check")
        };
        if self.stage {
            let words = git_add([path.as_str()]);
            return Some(NextAction::runs_as_printed(
                words,
                format!("stages the new record: check examines only tracked records unless discovery.include_untracked is set{fill}"),
            ));
        }
        (!self.to_fill.is_empty()).then(|| {
            NextAction::runs_as_printed(
                ["urzua", "check", path.as_str()],
                format!("checks the new record once you {fields} (listed in to_fill)"),
            )
        })
    }
}

/// `urzua fix`'s report (SPEC-0008): `status` already carries the
/// not-run/partial-failure/ok/repairs-available distinction `run_fix`
/// computed today -- `exit_code()` just reads it back.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FixReport {
    pub status: FixStatus,
    pub as_of: AsOf,
    pub population: Population,
    pub repairs: Vec<crate::fix::Repair>,
    /// Stale evidence pins, listed (or, after `--apply`, re-pinned) by
    /// `urzua fix --rebaseline` (`MILE-181`); absent otherwise.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rebaselines: Vec<crate::fix::Rebaseline>,
    /// Scoped pins that do not resolve and so cannot be re-pinned, each with
    /// its reason (`ADR-74`); absent when every pin resolves.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub failed_pins: Vec<crate::fix::FailedPin>,
    pub failed: Vec<FixFailure>,
    /// Who the written rows name and on what footing (`ADR-89` section 5);
    /// absent when nothing was applied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<AttestationReport>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
    /// The command that clears a failure the caller must act on first.
    #[serde(skip)]
    pub failure_action: Option<NextAction>,
    /// The base a planned or created revision log was checked against.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision_log_base: Option<RevisionLogBase>,
}

/// What a run that plans or creates a revision log compared committed copies
/// against: the base ref, the commit read and whether the ref is
/// remote-tracking, local or absent.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RevisionLogBase {
    #[serde(rename = "ref")]
    pub reference: Option<String>,
    pub commit: Option<String>,
    pub kind: &'static str,
}

/// The identity `fix --apply` wrote under (`ADR-89` section 5).
#[derive(Debug, Clone, serde::Serialize)]
pub struct AttestationReport {
    pub name: String,
    pub source: crate::fix::IdentitySource,
    pub actor: crate::fix::ActorKind,
    /// The `--by` a verified `gh` login replaced, when they differ.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
    /// The login `gh` verified, beside an `asserted` name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified_login: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FixStatus {
    NotRun,
    PartialFailure,
    Ok,
    /// Detect mode found repairs, none applied yet.
    RepairsAvailable,
    /// Apply mode wrote one or more repairs, no failures -- distinct from
    /// `RepairsAvailable` so a completed apply doesn't read as still-pending.
    Applied,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FixFailure {
    pub record: PathBuf,
    pub error: String,
}

impl Report for FixReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        match self.status {
            FixStatus::NotRun => ExitCode::from(2),
            FixStatus::PartialFailure => ExitCode::from(1),
            FixStatus::Ok | FixStatus::RepairsAvailable | FixStatus::Applied => ExitCode::from(0),
        }
    }
    fn next_action(&self) -> Option<NextAction> {
        if let Some(next) = unmerged_next_action(&self.notices) {
            return Some(next);
        }
        if let Some(next) = &self.failure_action {
            return Some(next.clone());
        }
        match self.status {
            FixStatus::RepairsAvailable if !self.repairs.is_empty() => {
                let ids = distinct_ids(self.repairs.iter().map(|r| &r.record))?;
                let mut words: Vec<String> = ["urzua", "fix", "--apply", "--ids"]
                    .map(String::from)
                    .to_vec();
                words.push(ids.join(","));
                words.extend(["--actor", "agent"].map(String::from));
                Some(NextAction::runs_as_printed(
                    words,
                    format!("writes {}", plural(self.repairs.len(), "repair")),
                ))
            }
            FixStatus::RepairsAvailable if !self.rebaselines.is_empty() => {
                let ids = distinct_ids(self.rebaselines.iter().map(|r| &r.record))?;
                Some(attested_apply(
                    &["urzua", "fix", "--rebaseline"],
                    &ids,
                    REPIN_REASON,
                    "one sentence on what changed in each pinned file and why the evidence still holds, after reading its diff",
                    format!(
                        "re-pins {} once you have read the change",
                        plural(self.rebaselines.len(), "record")
                    ),
                ))
            }
            FixStatus::Ok | FixStatus::RepairsAvailable | FixStatus::PartialFailure => {
                let paths = notice_records(&self.notices, NOTICE_PINNED_DRIFT)?;
                let mut words: Vec<String> = ["urzua", "fix", "--rebaseline", "--ids"]
                    .map(String::from)
                    .to_vec();
                words.push(paths.join(","));
                Some(NextAction::runs_as_printed(
                    words,
                    format!(
                        "lists the stale pins of {} whose pinned file changed",
                        plural(paths.len(), "record")
                    ),
                ))
            }
            FixStatus::Applied => Some(NextAction::runs_as_printed(
                ["urzua", "check"],
                format!(
                    "re-checks the corpus after {}",
                    plural(self.repairs.len() + self.rebaselines.len(), "write")
                ),
            )),
            _ => None,
        }
    }
}

/// The distinct record paths, in first-seen order, as `--ids` carries them;
/// `None` when one holds a comma.
pub fn distinct_ids<'a>(paths: impl Iterator<Item = &'a PathBuf>) -> Option<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for path in paths {
        let id = path.display().to_string();
        if id.contains(',') {
            return None;
        }
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Some(ids)
}

/// `urzua supersede`'s report (`ADR-117`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct SupersedeReport {
    pub status: FixStatus,
    /// `detect` without `--apply`, else `apply`.
    pub mode: &'static str,
    pub old: SupersedeSide,
    pub new: SupersedeSide,
    /// NEW is not accepted yet, so only its own link is written.
    pub proposal: bool,
    /// Each record's edits, listed or, after `--apply`, written.
    pub writes: Vec<crate::supersede::Write>,
    pub failed: Vec<FixFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<AttestationReport>,
    pub notices: Vec<Notice>,
    /// An `authority` gate reserves the apply for a decider.
    #[serde(skip)]
    pub gated: bool,
}

/// One of the two records, as it stood before the command.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SupersedeSide {
    pub id: String,
    pub record: PathBuf,
    pub status: String,
}

impl Report for SupersedeReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        match self.status {
            FixStatus::NotRun => ExitCode::from(2),
            FixStatus::PartialFailure => ExitCode::from(1),
            FixStatus::Ok | FixStatus::RepairsAvailable | FixStatus::Applied => ExitCode::from(0),
        }
    }
    fn next_action(&self) -> Option<NextAction> {
        match self.status {
            FixStatus::RepairsAvailable if !self.gated => {
                let mut words = crate::supersede::preview_argv(&self.old.id, &self.new.id);
                words.extend(
                    ["--apply", "--actor", "agent", "--reason", SUPERSEDE_REASON].map(String::from),
                );
                Some(
                    NextAction::runs_as_printed(
                        words,
                        format!(
                            "writes {}, once the person who decides has asked for it",
                            plural(self.writes.len(), "record")
                        ),
                    )
                    .with_input(
                        SUPERSEDE_REASON,
                        "--reason",
                        "the words in which the person who decides asked for the replacement, on one line",
                    ),
                )
            }
            FixStatus::Applied => Some(NextAction::runs_as_printed(
                ["urzua", "check"],
                "re-checks the corpus after the supersession",
            )),
            _ => None,
        }
    }
}

/// `urzua index`'s report (`MILE-152`): each declared index artifact, and
/// whether regenerating it from the records changes it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct IndexReport {
    pub status: IndexStatus,
    pub indexes: Vec<IndexResult>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndexStatus {
    /// No index is declared, or the declaration could not be read: nothing ran.
    NotRun,
    /// At least one artifact could not be regenerated or written.
    PartialFailure,
    /// Every artifact already matches what regeneration produces.
    Ok,
    /// Detect mode: at least one artifact differs; nothing was written.
    RegenerationAvailable,
    /// Apply mode wrote at least one artifact, and none failed.
    Applied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndexOutcome {
    /// Already what regeneration produces; nothing to do.
    Current,
    /// Differs; detect mode left it alone.
    Stale,
    /// Differed; apply mode rewrote it.
    Written,
    /// Did not exist; apply mode created it.
    Created,
    /// Missing in detect mode; apply mode would create it.
    Missing,
    Failed,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct IndexResult {
    pub path: PathBuf,
    pub outcome: IndexOutcome,
    /// Records the regenerated index lists.
    pub entries: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Report for IndexReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        match self.status {
            IndexStatus::NotRun => ExitCode::from(2),
            IndexStatus::PartialFailure => ExitCode::from(1),
            IndexStatus::Ok | IndexStatus::RegenerationAvailable | IndexStatus::Applied => {
                ExitCode::from(0)
            }
        }
    }
}

/// `urzua refs refresh`'s report (`MILE-143`): the snapshot of issue and pull
/// request numbers it wrote. A refresh that could not fetch every page writes
/// nothing and is a `CouldNotRun`, never a partial snapshot.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RefsRefreshReport {
    pub status: ReportStatus,
    pub snapshot: PathBuf,
    pub repository: String,
    pub generated_at: String,
    pub outcome: RefsRefreshOutcome,
    pub issues: usize,
    pub pulls: usize,
    /// The highest issue or pull request number recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newest: Option<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RefsRefreshOutcome {
    /// There was no snapshot file; one was written.
    Created,
    /// The snapshot file changed.
    Written,
    /// The file already held exactly this content.
    Current,
}

impl Report for RefsRefreshReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(0)
    }
}

/// `urzua migrate schema --report`'s report (SPEC-0014) -- read-only preview,
/// same `Ok`-only status axis as `ExplainReport`/`GraphReport`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct MigrateSchemaReport {
    pub status: ReportStatus,
    pub field: String,
    pub population: Population,
    pub would_fail: Vec<crate::migrate::SchemaReportEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

impl Report for MigrateSchemaReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(0)
    }
}

#[cfg(test)]
mod tests {

    /// `Population` implements no `Add`, so the compiler refuses the obvious
    /// mistake outright.
    ///
    /// ```compile_fail
    /// use urzua_core::report::{Population, PopulationUnit};
    /// let a = Population::of(PopulationUnit::Field, 1041, 1041);
    /// let b = Population::of(PopulationUnit::Record, 315, 315);
    /// let _ = a + b;
    /// ```
    #[test]
    fn a_total_across_units_is_a_union_of_records_never_a_sum_of_populations() {
        // 1041 field slots and 315 records are the same 315 records counted
        // twice in different units. Adding the columns is how `records_examined`
        // came to report a number larger than the corpus (`BUG-90`), and the
        // accessors still make it typable even though `Population` has no `Add`.
        // `records_read_by_any_rule` is the replacement, and it must stay a
        // union: one record judged by five rules contributes one, not five.
        let path = |p: &str| std::path::PathBuf::from(p);
        let executed = vec![
            RuleExecution {
                rule: "field.quality".to_string(),
                population: Some(Population::of(PopulationUnit::Field, 4, 4)),
                status: RuleStatus::Ran,
                examined_records: vec![path("a.md"), path("b.md")],
                examined_paths: Vec::new(),
                unread_markers: Vec::new(),
                info_notes: Vec::new(),
            },
            RuleExecution {
                rule: "identity.collision".to_string(),
                population: Some(Population::of(PopulationUnit::Record, 2, 2)),
                status: RuleStatus::Ran,
                examined_records: vec![path("a.md"), path("b.md")],
                examined_paths: Vec::new(),
                unread_markers: Vec::new(),
                info_notes: Vec::new(),
            },
            RuleExecution {
                rule: "type.no-declared-spec".to_string(),
                population: Some(Population::of(PopulationUnit::RecordType, 1, 1)),
                status: RuleStatus::Ran,
                examined_records: vec![],
                examined_paths: Vec::new(),
                unread_markers: Vec::new(),
                info_notes: Vec::new(),
            },
        ];

        let naive_sum: usize = executed
            .iter()
            .filter_map(|e| e.population.as_ref())
            .map(|p| p.examined())
            .sum();
        assert_eq!(naive_sum, 7, "the mistake this guards against");
        assert_eq!(
            records_read_by_any_rule(&executed),
            2,
            "two records, however many rules and units judged them"
        );
    }

    /// `ADR-90`: a candidate a `scope: changed` rule did not judge has its own
    /// counter, apart from `out_of_scope` (which `config.scope-matches-nothing`
    /// reads) and from `Absent`.
    #[test]
    fn a_deferred_candidate_is_counted_apart_from_out_of_scope_and_absent() {
        let outcomes = [
            Outcome::Examined,
            Outcome::DeferredByScope,
            Outcome::DeferredByScope,
            Outcome::Absent,
            Outcome::OutOfScope,
            Outcome::Unreadable,
        ];
        let p = census(PopulationUnit::Field, outcomes.to_vec(), |o| *o);
        assert_eq!(
            (
                p.eligible(),
                p.examined(),
                p.out_of_scope(),
                p.unreadable(),
                p.deferred_by_scope()
            ),
            (6, 1, 1, 1, 2)
        );
    }

    /// Additive on the wire: absent when zero, so a rule that does not declare
    /// the option reports byte for byte what it did before.
    #[test]
    fn files_a_path_scope_did_not_read_are_eligible_and_deferred_never_examined() {
        let p = census(PopulationUnit::File, vec![1, 2], |_| Outcome::Examined)
            .with_deferred_by_scope(3);
        assert_eq!(
            (p.eligible(), p.examined(), p.deferred_by_scope()),
            (5, 2, 3)
        );
        assert_eq!(p.out_of_scope(), 0);
    }

    #[test]
    fn deferred_by_scope_is_serialized_only_when_it_is_non_zero() {
        let none = census(PopulationUnit::Field, vec![Outcome::Examined], |o| *o);
        let json = serde_json::to_value(none).unwrap();
        assert!(json.get("deferred_by_scope").is_none(), "{json}");
        assert_eq!(json["out_of_scope"], 0, "out_of_scope stays always-present");
        let some = census(PopulationUnit::Field, vec![Outcome::DeferredByScope], |o| {
            *o
        });
        let json = serde_json::to_value(some).unwrap();
        assert_eq!(json["deferred_by_scope"], 1, "{json}");
        assert_eq!(json["eligible"], 1);
        assert_eq!(json["examined"], 0);
    }

    #[test]
    fn a_rule_that_did_not_run_contributes_no_records() {
        let executed = vec![RuleExecution {
            rule: "field.quality".to_string(),
            population: None,
            status: RuleStatus::NotEnabled,
            examined_records: vec![std::path::PathBuf::from("a.md")],
            examined_paths: Vec::new(),
            unread_markers: Vec::new(),
            info_notes: Vec::new(),
        }];
        assert_eq!(records_read_by_any_rule(&executed), 0);
    }

    #[test]
    #[should_panic(expected = "exceeds eligible")]
    fn a_population_cannot_examine_more_than_it_was_eligible_for() {
        // Upheld by construction rather than checked after the fact: BUG-90
        // was a count exceeding the size of the corpus that nothing in the
        // report could contradict. Every test run and every dev build trips
        // the assertion; release clamps rather than emitting a number that
        // contradicts itself.
        let _ = Population::of(PopulationUnit::Record, 2, 5);
    }

    #[test]
    fn a_population_carries_the_unit_its_numbers_are_in() {
        let types = Population::of(PopulationUnit::RecordType, 6, 6);
        let records = Population::of(PopulationUnit::Record, 309, 309);
        assert_ne!(
            types.unit(),
            records.unit(),
            "six declarations and 309 records must not read as the same quantity"
        );
    }

    use super::*;

    fn warning_notice() -> Notice {
        Notice {
            severity: NoticeSeverity::Warning,
            subject: "test".to_string(),
            message: "a non-fatal observation".to_string(),
            detail: None,
        }
    }

    /// The invariant this whole design exists to protect: a `Notice` -- of
    /// any severity the type allows -- never moves the exit code either way.
    /// A successful report stays successful with notices attached...
    #[test]
    fn notices_never_move_a_successful_exit_code() {
        let report = CheckReport {
            as_of: AsOf {
                date: "2026-11-08".to_string(),
                source: AsOfSourceKind::Clock,
            },
            status: ReportStatus::Ok,
            files_examined: 1,
            examined: Examined {
                files: 1,
                name_ids: None,
                attachments: None,
            },
            records_read_by_any_rule: 0,
            rules_executed: vec![],
            rules_selected: None,
            scope: ScopeInfo {
                source: ScopeSource::TrackedSweep,
                base: None,
                record_types: vec![],
                include_untracked: false,
                untracked_included: 0,
                diff: None,
                at: None,
            },
            baseline: None,
            blocking: false,
            findings: vec![],
            notices: vec![warning_notice()],
            fail_on: Default::default(),
        };
        assert_eq!(Report::exit_code(&report), ExitCode::from(0));
    }

    fn report_with_warning(fail_on: crate::config::FailOn, waived: Option<&str>) -> CheckReport {
        CheckReport {
            as_of: AsOf {
                date: "2026-11-08".to_string(),
                source: AsOfSourceKind::Clock,
            },
            status: ReportStatus::FindingsPresent,
            files_examined: 1,
            examined: Examined {
                files: 1,
                name_ids: None,
                attachments: None,
            },
            records_read_by_any_rule: 1,
            rules_executed: vec![],
            rules_selected: None,
            scope: ScopeInfo {
                source: ScopeSource::TrackedSweep,
                base: None,
                record_types: vec![],
                include_untracked: false,
                untracked_included: 0,
                diff: None,
                at: None,
            },
            baseline: None,
            blocking: false,
            findings: vec![Finding {
                rule: "field.pending".to_string(),
                severity: FindingSeverity::Warning,
                file: PathBuf::from("docs/bugs/BUG-1.md"),
                line: None,
                message: "pending".to_string(),
                waived: waived.map(str::to_string),
                declared_severity: None,
                suggested_action: None,
                detail: None,
                needs: None,
                action_source: ActionSource::default(),
                identity: Vec::new(),
            }],
            notices: vec![],
            fail_on,
        }
    }

    fn finding_with_action(action: Option<SuggestedAction>) -> serde_json::Value {
        serde_json::to_value(Finding {
            rule: "field.quality".to_string(),
            severity: FindingSeverity::Error,
            file: PathBuf::from("docs/bugs/BUG-1.md"),
            line: None,
            message: "blank".to_string(),
            waived: None,
            declared_severity: None,
            suggested_action: action,
            detail: None,
            needs: None,
            action_source: ActionSource::default(),
            identity: Vec::new(),
        })
        .unwrap()
    }

    #[test]
    fn a_finding_without_an_action_has_no_suggested_action_key() {
        let json = finding_with_action(None);
        assert!(json.get("suggested_action").is_none(), "{json}");
    }

    #[test]
    fn an_action_serializes_its_kind_op_and_target_and_omits_what_was_not_computed() {
        let json = finding_with_action(Some(SuggestedAction {
            kind: ActionKind::EditField,
            op: Some(ActionOp::Set),
            target: ActionTarget {
                file: Some(PathBuf::from("docs/bugs/BUG-1.md")),
                field: Some("Regression-test".to_string()),
                ..Default::default()
            },
            value: None,
        }));
        assert_eq!(
            json["suggested_action"],
            serde_json::json!({
                "kind": "edit-field",
                "op": "set",
                "target": { "file": "docs/bugs/BUG-1.md", "field": "Regression-test" }
            })
        );
        // An uncomputed key is omitted, never null (`line: null` on the finding
        // itself is the shipped contract and not the action's).
        assert!(
            !json["suggested_action"].to_string().contains("null"),
            "{json}"
        );
    }

    #[test]
    fn a_value_is_a_string_a_list_of_strings_or_a_boolean() {
        let with = |value| {
            finding_with_action(Some(SuggestedAction {
                kind: ActionKind::EditConfig,
                op: Some(ActionOp::Set),
                target: ActionTarget {
                    file: Some(PathBuf::from(".urzua/config.yaml")),
                    key_path: Some(vec![
                        "record_types".into(),
                        "adr.v2".into(),
                        "known_fields".into(),
                    ]),
                    ..Default::default()
                },
                value: Some(value),
            }))["suggested_action"]
                .clone()
        };
        assert_eq!(with(ActionValue::Text("x".into()))["value"], "x");
        assert_eq!(
            with(ActionValue::List(vec![]))["value"],
            serde_json::json!([])
        );
        assert_eq!(with(ActionValue::Flag(true))["value"], true);
        // A key path is segments, never a dotted string, so a dotted name survives.
        assert_eq!(
            with(ActionValue::Flag(true))["target"]["key_path"],
            serde_json::json!(["record_types", "adr.v2", "known_fields"])
        );
    }

    #[test]
    fn a_kind_with_no_ops_serializes_without_one_and_a_command_carries_argv() {
        let json = finding_with_action(Some(SuggestedAction {
            kind: ActionKind::RunCommand,
            op: None,
            target: ActionTarget {
                argv: Some(vec!["urzua".into(), "index".into(), "--apply".into()]),
                ..Default::default()
            },
            value: None,
        }));
        assert_eq!(
            json["suggested_action"],
            serde_json::json!({ "kind": "run-command", "target": { "argv": ["urzua", "index", "--apply"] } })
        );
    }

    #[test]
    fn the_vocabulary_is_the_five_kinds_of_adr_73() {
        let names: Vec<&str> = ActionKind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(
            names,
            [
                "edit-field",
                "edit-section",
                "edit-config",
                "add-record",
                "run-command"
            ]
        );
        for kind in ActionKind::ALL {
            let serialized = serde_json::to_value(kind).unwrap();
            assert_eq!(serialized, kind.as_str());
        }
    }

    #[test]
    fn a_warning_exits_0_by_default_and_1_when_fail_on_is_warning() {
        use crate::config::FailOn;
        let default = report_with_warning(FailOn::Error, None);
        assert_eq!(CheckReport::exit_code(&default), 0);
        let strict = report_with_warning(FailOn::Warning, None);
        assert_eq!(CheckReport::exit_code(&strict), 1);
    }

    #[test]
    fn an_info_finding_never_trips_fail_on_and_serializes_as_info() {
        use crate::config::FailOn;
        for fail_on in [FailOn::Error, FailOn::Warning] {
            let mut r = report_with_warning(fail_on, None);
            r.findings[0].severity = FindingSeverity::Info;
            assert_eq!(CheckReport::exit_code(&r), 0, "{fail_on:?}");
        }
        assert_eq!(serde_json::to_value(FindingSeverity::Info).unwrap(), "info");
    }

    #[test]
    fn a_waived_warning_never_fails_under_fail_on_warning() {
        use crate::config::FailOn;
        let waived = report_with_warning(FailOn::Warning, Some("WAIVER-1"));
        assert_eq!(CheckReport::exit_code(&waived), 0);
    }

    /// ...and a not-run report stays not-run, whether or not notices are
    /// attached -- `notices` is orthogonal to `status`/`blocking` in both
    /// directions.
    #[test]
    fn notices_never_move_a_not_run_exit_code() {
        let without_notices = CouldNotRun::new(FailureKind::Internal, "could not run");
        let with_notices = CouldNotRun {
            notices: vec![warning_notice()],
            ..CouldNotRun::new(FailureKind::Internal, "could not run")
        };
        assert_eq!(
            Report::exit_code(&without_notices),
            Report::exit_code(&with_notices)
        );
        assert_eq!(Report::exit_code(&with_notices), ExitCode::from(2));
    }

    fn finding_offering(
        severity: FindingSeverity,
        waived: Option<&str>,
        argv: Option<&[&str]>,
    ) -> Finding {
        let mut f = Finding::new("r", severity, "a.md", ActionSource::new("v"), "m");
        f.waived = waived.map(str::to_string);
        f.suggested_action = argv.map(|argv| SuggestedAction {
            kind: ActionKind::RunCommand,
            op: None,
            target: ActionTarget {
                argv: Some(argv.iter().map(|s| s.to_string()).collect()),
                ..Default::default()
            },
            value: None,
        });
        f
    }

    #[test]
    fn next_action_prefers_fix_then_index_and_unions_the_records_it_names() {
        let fix1 = ["urzua", "fix", "--apply", "--ids", "docs/adr/ADR-1-a.md"];
        let fix2 = ["urzua", "fix", "--apply", "--ids", "docs/adr/ADR-2 b.md"];
        let index = ["urzua", "index", "--apply"];
        let all = [
            finding_offering(FindingSeverity::Error, None, Some(&index)),
            finding_offering(FindingSeverity::Error, None, Some(&fix1)),
            finding_offering(FindingSeverity::Warning, None, Some(&fix2)),
            finding_offering(FindingSeverity::Error, None, Some(&fix1)),
            finding_offering(FindingSeverity::Error, None, None),
        ];
        let n = next_action_for_findings(&all).unwrap();
        assert_eq!(
            n.command(),
            "urzua fix --apply --ids 'docs/adr/ADR-1-a.md,docs/adr/ADR-2 b.md'"
        );
        assert_eq!(n.reason, "repairs 3 of 5 findings");
        let n = next_action_for_findings(&all[..1]).unwrap();
        assert_eq!(n.command(), "urzua index --apply");
        assert_eq!(n.reason, "regenerates the index for 1 of 1 finding");
    }

    #[test]
    fn a_fix_finding_naming_a_record_with_a_comma_gives_no_next_action() {
        let fix = ["urzua", "fix", "--apply", "--ids", "docs/a,b.md"];
        let f = finding_offering(FindingSeverity::Error, None, Some(&fix));
        assert_eq!(next_action_for_findings(&[f]), None);
    }

    #[test]
    fn next_action_ignores_waived_and_info_findings_and_is_none_without_a_run_command() {
        let fix = ["urzua", "fix", "--apply", "--ids", "ADR-1"];
        let waived = finding_offering(FindingSeverity::Error, Some("WAIVER-1"), Some(&fix));
        let info = finding_offering(FindingSeverity::Info, None, Some(&fix));
        let human = finding_offering(FindingSeverity::Error, None, None);
        assert_eq!(next_action_for_findings(&[waived, info, human]), None);
        assert_eq!(next_action_for_findings(&[]), None);
    }
}

/// What `urzua fix --conflicts` found and did (`MILE-284`): every record git
/// lists as unmerged, by kind of conflict, each resolvable, resolved or
/// refused with its reason.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ConflictsReport {
    pub status: ConflictsStatus,
    pub as_of: AsOf,
    pub conflicts: Vec<Conflict>,
    /// Unmerged files that are not records: listed, never touched.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_unmerged: Vec<PathBuf>,
    pub failed: Vec<FixFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<AttestationReport>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConflictsStatus {
    NotRun,
    /// Git lists no unmerged file: there was nothing to look at.
    NothingConflicted,
    /// Unmerged files exist, none of them a record.
    NoRecordConflicts,
    /// Some records were refused (or an `--ids` entry matched none).
    PartialFailure,
    /// Every conflicted record is resolvable; nothing written yet.
    Resolvable,
    /// Every selected record was resolved and written.
    Resolved,
}

/// The kind of conflict a record is in. `pin` is a conflict only in what a
/// re-pin writes; more kinds are added beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConflictKind {
    Pin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConflictOutcome {
    Resolvable,
    Resolved,
    Refused,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Conflict {
    pub record: PathBuf,
    pub kind: ConflictKind,
    pub outcome: ConflictOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<crate::conflicts::PinOutcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Revision-log rows the two sides added, kept.
    pub rows_kept: usize,
    /// Pinned files still unmerged that this record waits on: resolve and
    /// stage them first, then re-run `urzua fix --conflicts`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub waits_on: Vec<PathBuf>,
    /// For a pin that cannot be recomputed (its file was merged by hand):
    /// the `git checkout` side that holds the merged-in record, whose pins
    /// are the base's, so an ordinary re-pin from it chains from them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub take_side: Option<String>,
}

impl Report for ConflictsReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        match self.status {
            ConflictsStatus::NotRun => ExitCode::from(2),
            ConflictsStatus::PartialFailure => ExitCode::from(1),
            _ => ExitCode::from(0),
        }
    }
    fn next_action(&self) -> Option<NextAction> {
        let records = |o: ConflictOutcome| -> Vec<String> {
            self.conflicts
                .iter()
                .filter(|c| c.outcome == o)
                .map(|c| c.record.display().to_string())
                .collect()
        };
        match self.status {
            ConflictsStatus::Resolvable => Some(NextAction::runs_as_printed(
                [
                    "urzua",
                    "fix",
                    "--conflicts",
                    "--apply",
                    "--force",
                    "--actor",
                    "agent",
                ],
                format!(
                    "writes {}",
                    plural(records(ConflictOutcome::Resolvable).len(), "resolution")
                ),
            )),
            ConflictsStatus::Resolved => Some(NextAction::runs_as_printed(
                git_add(
                    self.conflicts
                        .iter()
                        .filter(|c| c.outcome == ConflictOutcome::Resolved)
                        .map(|c| c.record.to_str().unwrap_or_default()),
                ),
                "fix --conflicts does not stage: stage the resolved records, then continue the merge or rebase",
            )),
            ConflictsStatus::PartialFailure => {
                let mut files: Vec<String> = Vec::new();
                let mut waiting = 0;
                for c in self.conflicts.iter().filter(|c| !c.waits_on.is_empty()) {
                    waiting += 1;
                    for f in &c.waits_on {
                        let f = f.display().to_string();
                        if !files.contains(&f) {
                            files.push(f);
                        }
                    }
                }
                let mut diff = vec!["git".to_string(), "diff".to_string(), "--".to_string()];
                diff.extend(files.iter().map(|f| format!(":/{f}")));
                if waiting == 0 {
                    return take_side_next_action(&self.conflicts).or_else(|| {
                        self.failed
                            .iter()
                            .any(|f| f.error.contains("--ids entry"))
                            .then(|| {
                                NextAction::runs_as_printed(
                                    ["urzua", "fix", "--conflicts"],
                                    "lists the unmerged records, each by its repo-relative path",
                                )
                            })
                    });
                }
                (waiting > 0).then(|| NextAction::runs_as_printed(
                    diff,
                    format!(
                        "{} on pinned files that are still unmerged ({}). This shows their conflicts; resolve them in the files, then run `{}`, then `urzua fix --conflicts`",
                        if waiting == 1 { "1 record waits".to_string() } else { format!("{waiting} records wait") },
                        files.join(", "),
                        shell_command(&git_add(files.iter().map(String::as_str)))
                    ),
                ))
            }
            _ => None,
        }
    }
}

/// `git checkout --theirs -- :/<record>...` for the records refused because
/// a pinned file was merged by hand: the first step of the sequence that ends
/// with a re-pin chaining from the base's hash.
fn take_side_next_action(conflicts: &[Conflict]) -> Option<NextAction> {
    let side = conflicts.iter().find_map(|c| c.take_side.clone())?;
    let records: Vec<&str> = conflicts
        .iter()
        .filter(|c| c.take_side.as_deref() == Some(side.as_str()))
        .filter_map(|c| c.record.to_str())
        .collect();
    let mut words = vec![
        "git".to_string(),
        "checkout".to_string(),
        side,
        "--".to_string(),
    ];
    words.extend(records.iter().map(|r| format!(":/{r}")));
    Some(NextAction::runs_as_printed(
        words,
        format!(
            "{} cannot have its pins recomputed because a pinned file was merged by hand. This takes the merged-in side's version, whose pins are the base's; then `{}`, then re-pin each with a person's reason: `urzua fix --rebaseline --apply --ids {} --actor agent --reason \"{MERGED_REASON}\"`",
            if records.len() == 1 { "1 record".to_string() } else { format!("{} records", records.len()) },
            shell_command(&git_add(records.iter().copied())),
            records.join(",")
        ),
    ))
}

/// The subject of the notice `check` and `fix --rebaseline` raise when git
/// lists records as unmerged (`MILE-284`).
pub const UNMERGED_RECORDS: &str = "unmerged-records";

/// The subject of the `check --base` notice listing the pins a diff
/// recomputed on merge (`MILE-284`).
pub const PINS_RECOMPUTED_ON_MERGE: &str = "pins-recomputed-on-merge";

/// `urzua fix --conflicts` when a run noticed unmerged records: until they are
/// resolved no other finding about them can be trusted.
fn unmerged_next_action(notices: &[Notice]) -> Option<NextAction> {
    notices
        .iter()
        .find(|n| n.subject == UNMERGED_RECORDS)
        .map(|n| NextAction::runs_as_printed(["urzua", "fix", "--conflicts"], n.message.clone()))
}
