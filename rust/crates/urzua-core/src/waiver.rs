//! A suppression record -- a waiver, in this repository's word -- is a
//! first-class record (RFC-0015, ADR-0011): reviewable,
//! authored, with a required reason and an optional expiry -- never a
//! config-level ignore list. A waived finding is listed, never omitted;
//! `status`/`blocking` are computed from non-waived findings only.

use crate::config::{CiteRequirement, Config, PermanentDecl};
use crate::field_state::{classify_against_template, classify_with};
use crate::record::Record;
use crate::report::Finding;
use crate::status_model::StatusDecl;
use crate::FieldState;

/// What the config declares about the suppression type: its name, the fields
/// a suppression must carry to take effect (`effective_requires`, `BUG-177`)
/// and the type's pending vocabulary, which decides what counts as a pending
/// value there.
#[derive(Debug, Clone, Default)]
pub struct SuppressionType {
    pub name: String,
    pub effective_requires: Vec<String>,
    pub declared: Option<StatusDecl>,
    /// The type's template header as `field -> value` (read by the caller from
    /// `.urzua/templates/<type>.md`): a required field still holding the
    /// template's text for it is a placeholder. Empty when there is no template.
    pub template: std::collections::HashMap<String, String>,
    /// Where a suppression without `Expires` may take effect (`ADR-86`).
    /// `None` is "not declared": permanence is allowed for any rule, as it
    /// always was. `Some` closes permanence for every rule it does not list.
    pub permanent: Option<Vec<PermanentDecl>>,
    /// The type's `rejected_values` (`MILE-233`), added to the built-in floor.
    pub rejected_values: Vec<String>,
    /// The type's `waiver_fields` (`MILE-233`).
    pub fields: crate::config::WaiverFields,
}

impl SuppressionType {
    /// The field a draft's reason is written to: `Reason` unless declared.
    pub fn reason_field(&self) -> &str {
        self.fields.reason.as_deref().unwrap_or("Reason")
    }

    /// The field a draft's owner is written to: `Owner` unless declared.
    pub fn owner_field(&self) -> &str {
        self.fields.owner.as_deref().unwrap_or("Owner")
    }

    /// Whether `value` is one of the type's `statuses.placeholders`, as a whole
    /// value ignoring case. For a suppression these only add to the built-in
    /// words, never replace them.
    fn is_declared_placeholder(&self, value: &str) -> bool {
        let value = value.trim().to_lowercase();
        self.declared
            .as_ref()
            .and_then(|d| d.placeholders.as_ref())
            .is_some_and(|words| words.iter().any(|w| w.to_lowercase() == value))
    }

    /// Whether `value` is a declared `rejected_values` entry, as a whole value
    /// ignoring case.
    pub fn is_rejected(&self, value: &str) -> bool {
        let value = value.trim().to_lowercase();
        self.rejected_values
            .iter()
            .any(|r| r.to_lowercase() == value)
    }

    /// A suppression type that requires nothing beyond `Rule` and `Scope`.
    pub fn named(name: &str) -> Self {
        SuppressionType {
            name: name.to_string(),
            ..Default::default()
        }
    }

    pub fn from_config(config: &Config) -> Self {
        let name = config.suppression_type();
        let declared = config.record_types.get(name);
        SuppressionType {
            name: name.to_string(),
            effective_requires: declared
                .and_then(|t| t.effective_requires.clone())
                .unwrap_or_default(),
            declared: declared.and_then(|t| t.status_decl()),
            template: Default::default(),
            permanent: declared.and_then(|t| t.permanent.clone()),
            rejected_values: declared
                .and_then(|t| t.rejected_values.clone())
                .unwrap_or_default(),
            fields: declared
                .and_then(|t| t.waiver_fields.clone())
                .unwrap_or_default(),
        }
    }

    /// How `value` reads as the field `field` of a suppression of this type:
    /// the one judgment `load_suppressions` makes of an `effective_requires`
    /// field, so a command that writes a value can prove how `check` will read it.
    pub fn field_state(&self, field: &str, value: Option<&str>) -> FieldState {
        if value.is_some_and(crate::field_state::is_blank_value) {
            return FieldState::Blank;
        }
        let mut state = classify_against_template(
            value,
            self.template.get(field).map(String::as_str),
            self.declared.as_ref(),
        );
        // The default vocabulary still applies to the whole value: a Reason
        // that is just `TBD` or `TODO` is a placeholder. It is a floor a type's
        // own `placeholders` cannot lower; `rejected_values` adds to it.
        if state == FieldState::Present {
            if let Some(default) = value.and_then(crate::field_state::whole_value_default_state) {
                state = default;
            } else if value.is_some_and(|v| self.is_rejected(v) || self.is_declared_placeholder(v))
            {
                state = FieldState::Placeholder;
            }
        }
        state
    }

    /// The same type, judging a placeholder against the template's text.
    pub fn with_template(mut self, template: &str) -> Self {
        self.template = crate::new_record::template_header_values(template);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suppression {
    pub id: String,
    pub rule: String,
    /// A file path, or `"*"` for every file the rule examines.
    pub scope: String,
    /// `YYYY-MM-DD`. `None` means permanent (RFC-0015 §1: a structural
    /// exception, not merely one nobody got around to fixing).
    pub expires: Option<String>,
    /// The `effective_requires` fields this suppression lacks: absent, blank,
    /// a placeholder or pending. Empty means it takes effect (`BUG-177`).
    pub unmet: Vec<String>,
    /// Why each `unmet` field is unmet, in the same order: blank (absent or
    /// empty), a placeholder, or pending. Lets the report say which, rather
    /// than calling a field that is present "missing".
    pub unmet_states: Vec<FieldState>,
    /// Whether the type's `permanent` declaration lets this suppression stand
    /// without an `Expires` (`ADR-86`).
    pub permanence: Permanence,
    /// The finding variant it covers, when it names one (`Variant`): a finding
    /// of another variant of the same rule in the same file is not covered.
    /// `None` is every variant, as before.
    pub variant: Option<String>,
    /// The configuration key path it covers, when it names one (`Key-path`):
    /// the finding's `suggested_action.target.key_path`. `None` is every key.
    pub key_path: Option<Vec<String>>,
}

/// The waiver header field naming the finding variant it covers. Reserved like
/// `Rule` and `Scope`: the engine reads it by name (`SPEC-10`).
pub const VARIANT_FIELD: &str = "Variant";
/// The waiver header field naming the configuration key path it covers.
pub const KEY_PATH_FIELD: &str = "Key-path";

/// The keys a `Key-path` value names: a YAML list or a comma-separated line
/// (a header value reads a list as its items joined by commas), brackets and
/// quotes around an item dropped. Blank is no path.
pub fn parse_key_path(value: &str) -> Option<Vec<String>> {
    let trimmed = value.trim().trim_start_matches('[').trim_end_matches(']');
    let keys: Vec<String> = trimmed
        .split(',')
        .map(|k| k.trim().trim_matches(['\'', '"']).trim().to_string())
        .filter(|k| !k.is_empty())
        .collect();
    (!keys.is_empty()).then_some(keys)
}

/// The key path a finding is at: the one its rule computed, else the one its
/// suggested action targets.
pub(crate) fn finding_key_path(finding: &Finding) -> Option<&[String]> {
    finding
        .action_source
        .target
        .key_path
        .as_deref()
        .or_else(|| {
            finding
                .suggested_action
                .as_ref()
                .and_then(|a| a.target.key_path.as_deref())
        })
}

// Implements: ADR-86 (a waiver without Expires is governed by the declared `permanent` vocabulary)
/// How a suppression stands under the type's `permanent` declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Permanence {
    /// Not governed: it has an `Expires`, or the type declares no `permanent`.
    Ungoverned,
    /// Permanent, and allowed under this category.
    Allowed { category: String },
    /// Permanent, and not allowed; it takes effect for nothing.
    Refused(PermanenceRefusal),
}

/// The unmet requirement of a permanent suppression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermanenceRefusal {
    /// The type declares `permanent` and lists no entry for the rule.
    RuleNotListed,
    /// The category field is absent, blank, a placeholder or pending.
    CategoryMissing { field: String, allowed: Vec<String> },
    /// The category field holds a value outside the rule's vocabulary.
    CategoryUnlisted {
        field: String,
        value: String,
        allowed: Vec<String>,
    },
    /// The category requires a citation and the cite field holds none.
    CiteMissing { field: String, category: String },
    /// The category requires a citation and it resolves to no record.
    CiteUnresolved {
        field: String,
        value: String,
        category: String,
    },
}

impl PermanenceRefusal {
    /// The header field the requirement is about, for the finding's action.
    pub fn field(&self) -> &str {
        match self {
            PermanenceRefusal::RuleNotListed => "Expires",
            PermanenceRefusal::CategoryMissing { field, .. }
            | PermanenceRefusal::CategoryUnlisted { field, .. }
            | PermanenceRefusal::CiteMissing { field, .. }
            | PermanenceRefusal::CiteUnresolved { field, .. } => field,
        }
    }

    /// What is unmet, in the words of the finding.
    pub fn describe(&self, rule: &str) -> String {
        match self {
            PermanenceRefusal::RuleNotListed => format!(
                "it has no Expires and its type declares `permanent` without an entry for '{rule}', so permanence is not allowed for that rule"
            ),
            PermanenceRefusal::CategoryMissing { field, allowed } => format!(
                "it has no Expires and no {field}; `permanent` allows it for '{rule}' only under one of: {}",
                allowed.join(", ")
            ),
            PermanenceRefusal::CategoryUnlisted {
                field,
                value,
                allowed,
            } => format!(
                "it has no Expires and its {field} '{value}' is not one `permanent` allows for '{rule}': {}",
                allowed.join(", ")
            ),
            PermanenceRefusal::CiteMissing { field, category } => format!(
                "its category '{category}' requires a citation and {field} holds none"
            ),
            PermanenceRefusal::CiteUnresolved {
                field,
                value,
                category,
            } => format!(
                "its category '{category}' requires a citation and {field} '{value}' resolves to no record"
            ),
        }
    }
}

impl Suppression {
    /// A waiver with a passed expiry is not a waiver (RFC-0015 §3): treated
    /// as though it doesn't exist, with no separate "expired" state to
    /// configure.
    ///
    /// Both sides are compared as calendar dates. A value that is not a real
    /// `YYYY-MM-DD` date (`soon`, `2026-9-16`, `2026-99-99`, `2026-02-30`)
    /// would otherwise sort above every real date and suppress findings
    /// forever, so it expires immediately instead -- this mechanism may fail
    /// toward more findings, never fewer.
    pub fn is_active(&self, today: &str) -> bool {
        match &self.expires {
            None => true,
            Some(expires) => match (calendar_date(expires), calendar_date(today)) {
                (Some(expires), Some(today)) => today <= expires,
                _ => false,
            },
        }
    }

    /// Whether it carries every field the type requires for it to take effect.
    /// Separate from `is_active`: an ineffective suppression is reported as
    /// such, where an expired one is reported as expired.
    pub fn is_effective(&self) -> bool {
        self.unmet.is_empty() && !matches!(self.permanence, Permanence::Refused(_))
    }

    /// The category it stands permanent under, when it does.
    pub fn permanent_category(&self) -> Option<&str> {
        match &self.permanence {
            Permanence::Allowed { category } => Some(category),
            _ => None,
        }
    }

    /// Whether it names the finding: its rule, a scope holding the finding's
    /// file, and the variant and key path it narrows to, when it narrows. The
    /// judgement without expiry, effect or waivability.
    pub fn names(&self, finding: &Finding) -> bool {
        if self.rule != finding.rule {
            return false;
        }
        if self.scope != "*" && finding.file.to_string_lossy() != self.scope {
            return false;
        }
        if let Some(variant) = &self.variant {
            if finding.action_source.variant != variant {
                return false;
            }
        }
        match &self.key_path {
            Some(wanted) => finding_key_path(finding) == Some(wanted.as_slice()),
            None => true,
        }
    }

    /// Whether it narrows to a variant or a key path.
    pub fn is_narrowed(&self) -> bool {
        self.variant.is_some() || self.key_path.is_some()
    }

    pub fn covers(&self, finding: &Finding) -> bool {
        // A variant its rule declares `unwaivable` is cleared by evidence, not
        // by a rule-level waiver (`ADR-96`).
        self.names(finding) && crate::rules::finding_is_waivable(finding)
    }
}

/// Parse suppression records out of the discovered corpus: the records of the
/// type named `suppression_type`, which the config declares with
/// `role: suppression` (`Config::suppression_type`) -- the engine knows no
/// type name. A suppression missing
/// `Rule` or `Scope` is skipped rather than crashing the run -- a malformed
/// waiver should never take down `check` itself, and an un-parseable waiver
/// simply waives nothing, which fails toward more findings, not fewer.
pub fn load_suppressions(
    records: &[Record],
    suppression_type: &SuppressionType,
) -> Vec<Suppression> {
    let known: std::collections::HashSet<crate::values::RecordId> = records
        .iter()
        .filter_map(crate::rules::record_id)
        .map(|id| crate::values::RecordId::new(&id))
        .collect();
    records
        .iter()
        .filter(|r| r.record_type == suppression_type.name)
        .filter_map(|r| {
            // Reserved keys (Header::get_reserved), not adopter vocabulary --
            // a waiver record spelling these in another case has made a typo,
            // not declared a different field, and reading them exactly would
            // drop a waiver that should apply.
            let rule = r.header.get_reserved("Rule")?.to_string();
            let scope = r.header.get_reserved("Scope")?.to_string();
            // A present but empty `Expires` (`Expires:` or `null`) is kept as
            // `Some("")`: not a calendar date, so the waiver is expired and covers
            // nothing. Reading it as absent would make it permanent.
            let expires = r.header.get_reserved("Expires").map(|s| s.to_string());
            // Blank is not narrowing: a template's empty `Variant:` covers
            // every variant, as a waiver written before the field did.
            let variant = r
                .header
                .get_reserved(VARIANT_FIELD)
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string);
            let key_path = r
                .header
                .get_reserved(KEY_PATH_FIELD)
                .and_then(parse_key_path);
            // A prose field is a placeholder only when its whole trimmed value
            // is the template's text for it or a declared pending value; the
            // word "pending" inside a real sentence is a real reason.
            let (mut unmet, mut unmet_states): (Vec<String>, Vec<FieldState>) = suppression_type
                .effective_requires
                .iter()
                .filter_map(|field| {
                    let state = suppression_type.field_state(field, r.header.get(field));
                    (state != FieldState::Present).then(|| (field.clone(), state))
                })
                .unzip();
            // A declared rejected `Expires` (a sentinel date) is unmet even
            // where the type does not list `Expires` in `effective_requires`.
            if expires
                .as_deref()
                .is_some_and(|e| suppression_type.is_rejected(e))
                && !unmet.iter().any(|f| f == "Expires")
            {
                unmet.push("Expires".to_string());
                unmet_states.push(FieldState::Placeholder);
            }
            let permanence =
                judge_permanence(r, &rule, expires.is_some(), suppression_type, &known);
            Some(Suppression {
                id: r.path.to_string_lossy().to_string(),
                rule,
                scope,
                expires,
                unmet,
                unmet_states,
                permanence,
                variant,
                key_path,
            })
        })
        .collect()
}

/// Whether the type's `permanent` declaration lets a suppression without
/// `Expires` take effect (`ADR-86`): its rule has an entry, its reason field
/// holds one of the entry's categories, and its cite field resolves to a record
/// when the category requires one. A suppression with an `Expires`, or a type
/// that declares nothing, is not governed here.
fn judge_permanence(
    record: &Record,
    rule: &str,
    has_expiry: bool,
    suppression_type: &SuppressionType,
    known: &std::collections::HashSet<crate::values::RecordId>,
) -> Permanence {
    use PermanenceRefusal::*;
    let Some(entries) = &suppression_type.permanent else {
        return Permanence::Ungoverned;
    };
    if has_expiry {
        return Permanence::Ungoverned;
    }
    let Some(entry) = entries.iter().find(|e| e.rule == rule) else {
        return Permanence::Refused(RuleNotListed);
    };
    let field = entry.reason_field.clone();
    let allowed: Vec<String> = entry.categories.iter().map(|c| c.name.clone()).collect();
    let value = record.header.get(&field);
    if classify_with(value, suppression_type.declared.as_ref()) != FieldState::Present {
        return Permanence::Refused(CategoryMissing { field, allowed });
    }
    let value = value.unwrap_or_default().trim();
    let Some(category) = entry.categories.iter().find(|c| c.name == value) else {
        return Permanence::Refused(CategoryUnlisted {
            field,
            value: value.to_string(),
            allowed,
        });
    };
    if category.cite == Some(CiteRequirement::Required) {
        // Validated at load: a category requiring a citation has a cite field.
        let cite_field = entry.cite_field.clone().unwrap_or_default();
        let cited = record.header.get(&cite_field).unwrap_or_default();
        let references = crate::rules::extract_references(cited);
        if references.is_empty() {
            return Permanence::Refused(CiteMissing {
                field: cite_field,
                category: category.name.clone(),
            });
        }
        if let Some(missing) = references
            .iter()
            .find(|r| !known.contains(&crate::values::RecordId::new(r)))
        {
            return Permanence::Refused(CiteUnresolved {
                field: cite_field,
                value: missing.clone(),
                category: category.name.clone(),
            });
        }
    }
    Permanence::Allowed {
        category: category.name.clone(),
    }
}

/// Whether `value` is a real `YYYY-MM-DD` calendar date.
pub(crate) fn is_calendar_date(value: &str) -> bool {
    calendar_date(value).is_some()
}

/// A `YYYY-MM-DD` string as (year, month, day), or `None` when it is not a
/// real calendar date (month 13, 31 April, 29 February in a common year).
pub(crate) fn calendar_date(value: &str) -> Option<(u32, u32, u32)> {
    let bytes = value.as_bytes();
    let shaped = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && [0, 1, 2, 3, 5, 6, 8, 9]
            .iter()
            .all(|&i| bytes[i].is_ascii_digit());
    if !shaped {
        return None;
    }
    let year: u32 = value[0..4].parse().ok()?;
    let month: u32 = value[5..7].parse().ok()?;
    let day: u32 = value[8..10].parse().ok()?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    (1..=last).contains(&day).then_some((year, month, day))
}

/// Mark each finding covered by an active waiver. Findings are never
/// removed -- only annotated -- so the caller's `blocking` computation must
/// itself skip waived findings; this function does not touch severity.
pub fn apply_suppressions(findings: &mut [Finding], waivers: &[Suppression], today: &str) {
    for finding in findings.iter_mut() {
        for waiver in waivers
            .iter()
            .filter(|w| w.is_active(today) && w.is_effective())
        {
            if waiver.covers(finding) {
                finding.waived = Some(waiver.id.clone());
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{ActionSource, FindingSeverity};
    use std::path::PathBuf;

    fn finding(rule: &str, file: &str) -> Finding {
        Finding {
            rule: rule.to_string(),
            severity: FindingSeverity::Error,
            file: PathBuf::from(file),
            line: None,
            message: "x".to_string(),
            waived: None,
            declared_severity: None,
            suggested_action: None,
            detail: None,
            needs: None,
            action_source: ActionSource::default(),
            identity: Vec::new(),
        }
    }

    #[test]
    fn an_expiry_is_compared_as_a_calendar_date() {
        let w = |expires: &str| Suppression {
            id: "w1".into(),
            rule: "r".into(),
            scope: "*".into(),
            expires: Some(expires.into()),
            unmet: Vec::new(),
            unmet_states: Vec::new(),
            permanence: Permanence::Ungoverned,
            variant: None,
            key_path: None,
        };
        assert!(w("2028-02-29").is_active("2028-02-29"));
        assert!(!w("2026-02-29").is_active("2026-01-01"));
        assert!(w("2026-12-31").is_active("2026-11-07"));
        assert!(!w("2026-11-06").is_active("2026-11-07"));
    }

    /// A present but empty `Expires`, written `Expires:` or `Expires: null`, is
    /// not a date: the waiver is expired and covers nothing,
    /// never permanent. An absent `Expires` line keeps its meaning.
    #[test]
    fn an_empty_expires_leaves_the_waiver_without_effect() {
        let load = |line: &str| {
            let r = Record::parse(
                std::path::PathBuf::from("docs/waivers/WAIVER-1-x.md"),
                "waiver".to_string(),
                &format!("---\nRule: r.x\nScope: '*'\n{line}---\n"),
            );
            load_suppressions(&[r], &SuppressionType::named("waiver"))
        };
        for empty in ["Expires:\n", "Expires: null\n"] {
            let waivers = load(empty);
            assert_eq!(waivers.len(), 1, "{empty}");
            assert_eq!(waivers[0].expires.as_deref(), Some(""), "{empty}");
            assert!(!waivers[0].is_active("2026-11-17"), "{empty}");
        }
        let waivers = load("");
        assert_eq!(waivers[0].expires, None);
        assert!(waivers[0].is_active("2026-11-17"));
    }

    #[test]
    fn a_waiver_with_lowercase_keys_still_loads_observed_failing() {
        // Header::get went exact under ADR-57, and Rule/Scope/Expires are not
        // adopter vocabulary -- there is exactly one field the engine calls
        // Rule, so a hand-typed `rule:` is a typo, not a second field, and
        // reading it exactly silently dropped an active waiver.
        let r = Record::parse(
            std::path::PathBuf::from("docs/waivers/WAIVER-1-x.md"),
            "waiver".to_string(),
            "---
rule: header.required-fields
scope: docs/adr/ADR-1-x.md
---
",
        );
        let waivers = load_suppressions(&[r], &SuppressionType::named("waiver"));
        assert_eq!(
            waivers.len(),
            1,
            "a case-differing key must not drop the waiver"
        );
        assert_eq!(waivers[0].rule, "header.required-fields");
        assert_eq!(waivers[0].scope, "docs/adr/ADR-1-x.md");
    }

    #[test]
    fn a_permanent_waiver_is_always_active() {
        let w = Suppression {
            id: "w1".into(),
            rule: "r".into(),
            scope: "*".into(),
            expires: None,
            unmet: Vec::new(),
            unmet_states: Vec::new(),
            permanence: Permanence::Ungoverned,
            variant: None,
            key_path: None,
        };
        assert!(w.is_active("2020-01-01"));
        assert!(w.is_active("2099-01-01"));
    }

    #[test]
    fn an_expired_waiver_is_not_active() {
        let w = Suppression {
            id: "w1".into(),
            rule: "r".into(),
            scope: "*".into(),
            expires: Some("2026-01-01".into()),
            unmet: Vec::new(),
            unmet_states: Vec::new(),
            permanence: Permanence::Ungoverned,
            variant: None,
            key_path: None,
        };
        assert!(w.is_active("2025-12-31"));
        assert!(!w.is_active("2026-01-02"));
    }

    #[test]
    fn an_unparseable_expiry_does_not_suppress_observed_failing() {
        // `today <= expires` is a string compare, so any value sorting above
        // a date -- "soon", "TBD", or a single-digit month -- suppresses
        // forever. A waiver nobody can expire is the one failure this
        // mechanism must not have.
        for bad in [
            "soon",
            "TBD",
            "Q4",
            "2026-9-16",
            "2026-99-99",
            "2026-19-01",
            "2026-02-30",
            "2026-13-01",
            "2025-02-29",
        ] {
            let w = Suppression {
                id: "w1".into(),
                rule: "r".into(),
                scope: "*".into(),
                expires: Some(bad.into()),
                unmet: Vec::new(),
                unmet_states: Vec::new(),
                permanence: Permanence::Ungoverned,
                variant: None,
                key_path: None,
            };
            assert!(
                !w.is_active("2026-09-16"),
                "{bad:?} must not act as a permanent waiver"
            );
        }
    }

    #[test]
    fn a_matching_active_waiver_marks_the_finding_waived_not_removed() {
        let mut findings = vec![finding("field.quality", "docs/adr/0001-x.md")];
        let waivers = vec![Suppression {
            id: "docs/waiver/0001-x.md".into(),
            rule: "field.quality".into(),
            scope: "docs/adr/0001-x.md".into(),
            expires: None,
            unmet: Vec::new(),
            unmet_states: Vec::new(),
            permanence: Permanence::Ungoverned,
            variant: None,
            key_path: None,
        }];
        apply_suppressions(&mut findings, &waivers, "2026-09-04");

        assert_eq!(findings.len(), 1, "waiving must never remove a finding");
        assert_eq!(
            findings[0].waived,
            Some("docs/waiver/0001-x.md".to_string())
        );
    }

    #[test]
    fn a_wildcard_scope_covers_every_file_for_that_rule() {
        let mut findings = vec![
            finding("field.quality", "docs/adr/0001-x.md"),
            finding("field.quality", "docs/adr/0002-y.md"),
            finding("pointer.resolution", "docs/adr/0002-y.md"),
        ];
        let waivers = vec![Suppression {
            id: "w1".into(),
            rule: "field.quality".into(),
            scope: "*".into(),
            expires: None,
            unmet: Vec::new(),
            unmet_states: Vec::new(),
            permanence: Permanence::Ungoverned,
            variant: None,
            key_path: None,
        }];
        apply_suppressions(&mut findings, &waivers, "2026-09-04");

        assert!(findings[0].waived.is_some());
        assert!(findings[1].waived.is_some());
        assert!(
            findings[2].waived.is_none(),
            "a different rule must not be covered"
        );
    }

    #[test]
    fn an_expired_waiver_does_not_cover_anything() {
        let mut findings = vec![finding("field.quality", "docs/adr/0001-x.md")];
        let waivers = vec![Suppression {
            id: "w1".into(),
            rule: "field.quality".into(),
            scope: "*".into(),
            expires: Some("2020-01-01".into()),
            unmet: Vec::new(),
            unmet_states: Vec::new(),
            permanence: Permanence::Ungoverned,
            variant: None,
            key_path: None,
        }];
        apply_suppressions(&mut findings, &waivers, "2026-09-04");

        assert!(findings[0].waived.is_none());
    }

    fn reason_record(reason: Option<&str>) -> Record {
        let reason = reason.map(|r| format!("Reason: {r}\n")).unwrap_or_default();
        Record::parse(
            std::path::PathBuf::from("docs/waiver/WAIVER-1-x.md"),
            "waiver".to_string(),
            &format!("---\nRule: field.quality\nScope: '*'\n{reason}---\n"),
        )
    }

    fn requiring_reason() -> SuppressionType {
        SuppressionType {
            name: "waiver".into(),
            effective_requires: vec!["Reason".into()],
            ..Default::default()
        }
    }

    /// `BUG-177`: a suppression lacking a declared field, or holding a blank,
    /// the template's placeholder text or a declared pending value, is loaded
    /// (so it can be reported) but does not suppress.
    #[test]
    fn a_suppression_lacking_a_required_field_does_not_suppress_observed_failing() {
        let mut kind = requiring_reason()
            .with_template("---\nRule: x\nReason: why this exception is accepted\n---\n");
        kind.declared = Some(pending_decl());
        for (case, reason, state) in [
            ("absent", None, FieldState::Blank),
            ("blank", Some("''"), FieldState::Blank),
            (
                "template text",
                Some("why this exception is accepted"),
                FieldState::Placeholder,
            ),
            ("pending", Some("Pending"), FieldState::Pending),
            (
                "pending, padded",
                Some("'  Pending  '"),
                FieldState::Pending,
            ),
        ] {
            let loaded = load_suppressions(&[reason_record(reason)], &kind);
            assert_eq!(loaded.len(), 1, "{case}");
            assert_eq!(loaded[0].unmet, vec!["Reason".to_string()], "{case}");
            assert_eq!(loaded[0].unmet_states, vec![state], "{case}");
            let mut findings = vec![finding("field.quality", "docs/adr/0001-x.md")];
            apply_suppressions(&mut findings, &loaded, "2026-11-05");
            assert!(findings[0].waived.is_none(), "{case}");
        }
    }

    #[test]
    fn a_reason_with_no_letter_or_digit_does_not_suppress_observed_failing() {
        let kind = requiring_reason();
        for reason in [
            "'\u{2014}'",
            "'-'",
            "'--'",
            "'\u{2026}'",
            "'\u{1F44D}'",
            "'   '",
        ] {
            let loaded = load_suppressions(&[reason_record(Some(reason))], &kind);
            assert_eq!(loaded[0].unmet_states, vec![FieldState::Blank], "{reason}");
            assert!(!loaded[0].is_effective(), "{reason}");
            let mut findings = vec![finding("field.quality", "docs/adr/0001-x.md")];
            apply_suppressions(&mut findings, &loaded, "2026-11-05");
            assert!(findings[0].waived.is_none(), "{reason}");
        }
        let loaded = load_suppressions(&[reason_record(Some("n/a"))], &kind);
        assert!(
            loaded[0].is_effective(),
            "n/a has letters, so it is not blank"
        );
    }

    /// A Reason that is entirely a default placeholder word is not a real
    /// reason, whatever the case or padding; a sentence holding the word is.
    #[test]
    fn a_reason_that_is_only_a_default_placeholder_word_does_not_suppress_observed_failing() {
        for kind in [
            requiring_reason(),
            requiring_reason().with_template("---\nRule: x\nReason: why\n---\n"),
        ] {
            for reason in ["TBD", "tbd", "TODO", "'  Todo  '"] {
                let loaded = load_suppressions(&[reason_record(Some(reason))], &kind);
                assert_eq!(loaded[0].unmet, vec!["Reason".to_string()], "{reason}");
                assert_eq!(
                    loaded[0].unmet_states,
                    vec![FieldState::Placeholder],
                    "{reason}"
                );
                assert!(!loaded[0].is_effective(), "{reason}");
            }
            let loaded = load_suppressions(
                &[reason_record(Some("TBD until the upstream fix ships"))],
                &kind,
            );
            assert!(loaded[0].is_effective());
        }
    }

    fn pending_decl() -> StatusDecl {
        yaml_serde::from_str("values: [Open]\npending: [pending]\n").unwrap()
    }

    /// The word "pending" inside real prose is a real reason; only a whole value
    /// that is the declared pending value or the template's text is a placeholder.
    #[test]
    fn a_reason_containing_the_word_pending_in_prose_suppresses_observed_failing() {
        for kind in [
            requiring_reason(),
            SuppressionType {
                declared: Some(pending_decl()),
                ..requiring_reason()
            },
        ] {
            for reason in [
                "pending the upstream fix",
                "Deferred until the pending refactor lands",
                "TBD until the upstream fix ships",
            ] {
                let loaded = load_suppressions(&[reason_record(Some(reason))], &kind);
                assert!(loaded[0].is_effective(), "{reason}: {:?}", loaded[0]);
                assert!(loaded[0].unmet_states.is_empty(), "{reason}");
            }
        }
    }

    #[test]
    fn a_suppression_carrying_the_required_field_suppresses() {
        let loaded = load_suppressions(
            &[reason_record(Some("a structural exception"))],
            &requiring_reason(),
        );
        assert!(loaded[0].is_effective());
        let mut findings = vec![finding("field.quality", "docs/adr/0001-x.md")];
        apply_suppressions(&mut findings, &loaded, "2026-11-05");
        assert!(findings[0].waived.is_some());
    }

    #[test]
    fn without_effective_requires_a_reasonless_suppression_suppresses() {
        let loaded = load_suppressions(&[reason_record(None)], &SuppressionType::named("waiver"));
        assert!(loaded[0].is_effective());
    }

    fn permanent_type() -> SuppressionType {
        let entry = |rule: &str| PermanentDecl {
            rule: rule.into(),
            reason_field: "Category".into(),
            categories: vec![
                crate::config::PermanentCategory {
                    name: "perf".into(),
                    cite: None,
                },
                crate::config::PermanentCategory {
                    name: "decided".into(),
                    cite: Some(CiteRequirement::Required),
                },
            ],
            cite_field: Some("Justified-by".into()),
        };
        SuppressionType {
            name: "waiver".into(),
            permanent: Some(vec![entry("field.quality")]),
            ..Default::default()
        }
    }

    fn waiver_with(rule: &str, extra: &str) -> Record {
        Record::parse(
            std::path::PathBuf::from("docs/waiver/WAIVER-1-x.md"),
            "waiver".to_string(),
            &format!("---\nRule: {rule}\nScope: '*'\n{extra}---\n"),
        )
    }

    fn rfc(n: u32) -> Record {
        Record::parse(
            std::path::PathBuf::from(format!("docs/rfc/RFC-{n}-x.md")),
            "rfc".to_string(),
            "---\nStatus: Accepted\n---\n",
        )
    }

    fn permanence_of(rule: &str, extra: &str) -> Permanence {
        let corpus = [waiver_with(rule, extra), rfc(35)];
        load_suppressions(&corpus, &permanent_type())
            .remove(0)
            .permanence
    }

    #[test]
    fn a_permanent_waiver_stands_only_under_a_listed_category_observed_failing() {
        assert_eq!(
            permanence_of("field.quality", "Category: perf\n"),
            Permanence::Allowed {
                category: "perf".into()
            }
        );
        assert!(matches!(
            permanence_of("field.quality", "Category: whim\n"),
            Permanence::Refused(PermanenceRefusal::CategoryUnlisted { .. })
        ));
        for blank in ["", "Category: ''\n", "Category: TBD\n"] {
            assert!(
                matches!(
                    permanence_of("field.quality", blank),
                    Permanence::Refused(PermanenceRefusal::CategoryMissing { .. })
                ),
                "{blank:?}"
            );
        }
        assert_eq!(
            permanence_of("other.rule", "Category: perf\n"),
            Permanence::Refused(PermanenceRefusal::RuleNotListed)
        );
    }

    #[test]
    fn a_category_requiring_a_citation_needs_a_resolving_one() {
        assert!(matches!(
            permanence_of("field.quality", "Category: decided\n"),
            Permanence::Refused(PermanenceRefusal::CiteMissing { .. })
        ));
        assert!(matches!(
            permanence_of("field.quality", "Category: decided\nJustified-by: RFC-9\n"),
            Permanence::Refused(PermanenceRefusal::CiteUnresolved { .. })
        ));
        // A padded spelling resolves to the same record.
        for cite in ["RFC-35", "RFC-0035"] {
            assert_eq!(
                permanence_of(
                    "field.quality",
                    &format!("Category: decided\nJustified-by: {cite}\n")
                ),
                Permanence::Allowed {
                    category: "decided".into()
                },
                "{cite}"
            );
        }
    }

    #[test]
    fn an_expiry_or_an_undeclared_type_leaves_permanence_ungoverned() {
        assert_eq!(
            permanence_of("other.rule", "Expires: 2099-01-01\n"),
            Permanence::Ungoverned
        );
        let corpus = [waiver_with("other.rule", "")];
        let loaded = load_suppressions(&corpus, &SuppressionType::named("waiver"));
        assert_eq!(loaded[0].permanence, Permanence::Ungoverned);
        assert!(loaded[0].is_effective());
    }

    #[test]
    fn a_refused_permanent_waiver_suppresses_nothing() {
        let corpus = [waiver_with("field.quality", "Category: whim\n")];
        let loaded = load_suppressions(&corpus, &permanent_type());
        let mut findings = vec![finding("field.quality", "docs/adr/0001-x.md")];
        apply_suppressions(&mut findings, &loaded, "2026-11-05");
        assert!(findings[0].waived.is_none());
    }

    fn config_finding(variant: &'static str, key: &[&str]) -> Finding {
        Finding::new(
            "type.dir-matches-nothing",
            FindingSeverity::Warning,
            ".urzua/config.yaml",
            ActionSource::new(variant).key_path(key.iter().copied()),
            "x",
        )
    }

    fn config_waiver(variant: Option<&str>, key_path: Option<&str>) -> Suppression {
        Suppression {
            id: "docs/waiver/WAIVER-1-x.md".into(),
            rule: "type.dir-matches-nothing".into(),
            scope: ".urzua/config.yaml".into(),
            expires: None,
            unmet: Vec::new(),
            unmet_states: Vec::new(),
            permanence: Permanence::Ungoverned,
            variant: variant.map(str::to_string),
            key_path: key_path.and_then(parse_key_path),
        }
    }

    /// `SPEC-10`: a waiver may name the finding variant it excuses, so a finding
    /// of another variant of the same rule in the same file is no longer hidden.
    #[test]
    fn a_waiver_naming_a_variant_covers_only_findings_of_that_variant() {
        let mut findings = vec![
            config_finding("exempt-status-matches-nothing", &["a"]),
            config_finding("dir-missing", &["record_types", "condition", "dir"]),
        ];
        apply_suppressions(
            &mut findings,
            &[config_waiver(Some("exempt-status-matches-nothing"), None)],
            "2026-11-14",
        );
        assert!(findings[0].waived.is_some());
        assert!(
            findings[1].waived.is_none(),
            "a finding of another variant must not be covered"
        );
    }

    #[test]
    fn a_waiver_naming_a_key_path_covers_only_the_finding_at_that_key_path() {
        let mut findings = vec![
            config_finding("dir-missing", &["record_types", "milestone", "dir"]),
            config_finding("dir-missing", &["record_types", "condition", "dir"]),
        ];
        apply_suppressions(
            &mut findings,
            &[config_waiver(None, Some("record_types, milestone, dir"))],
            "2026-11-14",
        );
        assert!(findings[0].waived.is_some());
        assert!(findings[1].waived.is_none());
    }

    /// A waiver written before the fields existed names neither and still covers
    /// every finding of its rule in its file.
    #[test]
    fn a_waiver_naming_neither_still_covers_every_finding_of_its_rule_and_file() {
        let mut findings = vec![
            config_finding("exempt-status-matches-nothing", &["a"]),
            config_finding("dir-missing", &["record_types", "condition", "dir"]),
        ];
        apply_suppressions(&mut findings, &[config_waiver(None, None)], "2026-11-14");
        assert!(findings.iter().all(|f| f.waived.is_some()));
    }

    #[test]
    fn variant_and_key_path_are_read_from_the_header_and_blank_names_nothing() {
        let read = |extra: &str| {
            let r = Record::parse(
                std::path::PathBuf::from("docs/waiver/WAIVER-1-x.md"),
                "waiver".to_string(),
                &format!(
                    "---\nRule: type.dir-matches-nothing\nScope: .urzua/config.yaml\n{extra}---\n"
                ),
            );
            load_suppressions(&[r], &SuppressionType::named("waiver")).remove(0)
        };
        let w = read("Variant: dir-missing\nKey-path: [record_types, condition, dir]\n");
        assert_eq!(w.variant.as_deref(), Some("dir-missing"));
        assert_eq!(
            w.key_path.as_deref(),
            Some(&["record_types".to_string(), "condition".into(), "dir".into()][..])
        );
        let w = read("Variant: dir-missing\nKey-path: 'record_types, condition, dir'\n");
        assert_eq!(w.key_path.as_ref().map(Vec::len), Some(3));
        let blank = read("Variant:\nKey-path:\n");
        assert!(!blank.is_narrowed());
        assert!(!read("").is_narrowed());
    }
}
