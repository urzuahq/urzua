//! A record `urzua new` writes starts with no finding the author did not
//! cause: a field `new` has no value for is written empty and listed in
//! `to_fill`, and a status value the type declares is a real value in the
//! status field.

mod common;

use std::path::Path;

fn repo(label: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-cli-new-unset-{label}"));
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.email", "test@example.com"]);
    common::git(&dir, &["config", "user.name", "test"]);
    std::fs::write(dir.join("README.md"), "# project\n").unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn write(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn run(dir: &Path, args: &[&str]) -> serde_json::Value {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("not JSON: {e}\n{stdout}"))
}

/// `new`, then stage it as its report says: the report and the record's text.
fn new_staged(dir: &Path, record_type: &str) -> (serde_json::Value, String) {
    let report = run(dir, &["new", record_type, "First thing", "--by", "tester"]);
    let path = report["path"]
        .as_str()
        .unwrap_or_else(|| panic!("{report}"));
    common::git(dir, &["add", "--", path]);
    (
        report.clone(),
        std::fs::read_to_string(dir.join(path)).unwrap(),
    )
}

fn header(text: &str) -> &str {
    let body = text.strip_prefix("---\n").unwrap_or(text);
    &body[..body.find("\n---\n").unwrap_or(body.len())]
}

/// The findings `check` reports on `path`.
fn findings_on(dir: &Path, path: &str) -> Vec<serde_json::Value> {
    let report = run(dir, &["check"]);
    report["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"))
        .iter()
        .filter(|f| f["file"].as_str() == Some(path) || f["path"].as_str() == Some(path))
        .cloned()
        .collect()
}

fn to_fill_entries(report: &serde_json::Value) -> Vec<serde_json::Value> {
    report["to_fill"].as_array().cloned().unwrap_or_default()
}

/// Every finding about a header field `new` left empty is `field.quality`'s
/// true "empty" on a required field; an optional one draws nothing.
fn only_blank_required(findings: &[serde_json::Value], report: &serde_json::Value) {
    let entries = to_fill_entries(report);
    let named = |field: &str| entries.iter().find(|e| e["field"] == field).cloned();
    for f in findings {
        let message = f["message"].as_str().unwrap_or_default();
        for e in &entries {
            let field = e["field"].as_str().unwrap();
            let about = message.contains(&format!("'{field}'"))
                || message.starts_with(&format!("{field} "));
            if !about {
                continue;
            }
            assert_eq!(f["rule"], "field.quality", "{f}");
            assert!(message.contains("is empty"), "{f}");
            assert_eq!(named(field).unwrap()["required"], true, "{f}");
        }
        assert_ne!(f["rule"], "header.pointer-field-clean", "{f}");
    }
}

fn assert_header_invents_nothing(text: &str, report: &serde_json::Value) {
    let head = header(text);
    assert!(!head.contains("null"), "{text}");
    for e in to_fill_entries(report) {
        let field = e["field"].as_str().unwrap();
        let line = head
            .lines()
            .find(|l| {
                l.trim_matches(|c| c == '\'' || c == '"')
                    .starts_with(&format!("{field}:"))
            })
            .unwrap_or_else(|| panic!("{field} not written: {text}"));
        assert!(line.trim_end().ends_with(':'), "{field} not empty: {line}");
    }
}

#[test]
fn every_initialised_profile_writes_empty_fields_and_check_reports_only_blank_required_ones() {
    let dir = repo("profiles");
    run(dir.path(), &["init", "--types", "adr,rfc,spec,prd"]);
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "init"]);
    for t in ["adr", "rfc", "spec", "prd"] {
        let (report, text) = new_staged(dir.path(), t);
        assert_header_invents_nothing(&text, &report);
        let path = report["path"].as_str().unwrap();
        only_blank_required(&findings_on(dir.path(), path), &report);
    }
}

#[test]
fn the_adr_profile_leaves_deciders_empty_and_offers_no_placeholder_hint() {
    let dir = repo("adr-hint");
    run(dir.path(), &["init", "--types", "adr"]);
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "init"]);
    let report = run(dir.path(), &["new", "adr", "First thing", "--by", "tester"]);
    let text = std::fs::read_to_string(dir.join(report["path"].as_str().unwrap())).unwrap();
    assert!(text.contains("\nDeciders:\n"), "{text}");
    assert!(!text.contains("name(s)"), "{text}");
    let entry = to_fill_entries(&report)
        .into_iter()
        .find(|e| e["field"] == "Deciders")
        .unwrap_or_else(|| panic!("{report}"));
    // `name(s)` is a built-in placeholder word: it is not offered to write.
    assert_eq!(entry["hint"], serde_json::Value::Null, "{report}");
    assert!(entry["required"].is_boolean(), "{report}");
    let reason = report["next_action_reason"].as_str().unwrap_or_default();
    assert!(reason.contains("Deciders"), "{report}");
    assert!(
        report["next_action"]
            .as_str()
            .unwrap()
            .starts_with("git add"),
        "{report}"
    );
}

const CUSTOM_CONFIG: &str = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status, Kind, Owner]
    known_fields: [Parent, Up, Down, Decided, Labels, Notes]
    pointer_fields: [{name: Parent, targets: [task]}]
    narrative_fields: [Notes]
    field_values:
      Labels: [ui, api]
    statuses:
      values: [Todo, InProgress, Done]
      initial: [Todo]
      transitions:
        Todo: [InProgress]
        InProgress: [Done]
relation_pairs:
  - {name: link, forward: Up, inverse: Down, reciprocity: required, cross_type: false, types: [task], target_types: [task]}
rules:
  header.required-fields: error
  header.pointer-field-clean: warn
  header.field-set-consistency: error
  pointer.resolution: error
  pointer.target-type: error
  pointer.target-status:
    level: warn
    not_in: [Done]
  relation.pair-reciprocity: error
  relation.cross-type-disallowed: error
  field.quality: warn
  field.pending: warn
  field.value-not-declared: error
  field.untrimmed-value: warn
  field.leading-reserved-indicator: warn
  narrative-field.stale: warn
  date.field-valid:
    level: error
    date_fields: [Decided]
  status.undeclared-value: error
";

const CUSTOM_TEMPLATE: &str = "---
Status: Todo | InProgress | Done
Kind: feature | bug | chore
Parent: the task this one belongs to
Up: the task this one rolls up into
Down:
Decided: YYYY-MM-DD
Labels: ui, api
Notes: anything a reader needs
---
# NNNN — Title

## What

x
";

fn custom_repo(label: &str) -> common::TempDir {
    let dir = repo(label);
    write(dir.path(), ".urzua/config.yaml", CUSTOM_CONFIG);
    write(dir.path(), ".urzua/templates/task.md", CUSTOM_TEMPLATE);
    std::fs::create_dir_all(dir.join("docs/tasks")).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "config"]);
    dir
}

/// Pointer, relation, date, vocabulary and narrative fields left empty and
/// optional draw no finding from any of their rules; the empty required fields
/// draw `field.quality`'s true "empty".
#[test]
fn empty_optional_fields_of_every_kind_trip_no_rule_and_empty_required_ones_are_blank() {
    let dir = custom_repo("custom");
    let (report, text) = new_staged(dir.path(), "task");
    assert_header_invents_nothing(&text, &report);
    assert!(header(&text).contains("\nKind: feature\n"), "{text}");
    let fields: Vec<String> = to_fill_entries(&report)
        .iter()
        .map(|e| e["field"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        fields,
        ["Owner", "Parent", "Up", "Down", "Decided", "Labels", "Notes"],
        "{report}"
    );
    let labels = to_fill_entries(&report)
        .into_iter()
        .find(|e| e["field"] == "Labels")
        .unwrap();
    assert_eq!(labels["hint"], "allowed: ui, api", "{report}");
    assert_eq!(
        labels["allowed"],
        serde_json::json!(["ui", "api"]),
        "{report}"
    );
    let path = report["path"].as_str().unwrap();
    let findings = findings_on(dir.path(), path);
    only_blank_required(&findings, &report);
    let blank: Vec<&str> = findings
        .iter()
        .filter(|f| f["rule"] == "field.quality")
        .map(|f| f["message"].as_str().unwrap())
        .collect();
    assert_eq!(blank.len(), 1, "{findings:?}");
}

/// An empty optional pointer written by hand, as `Field:` or as an existing
/// record's `Field: null`, is no reference, not an unclean one.
#[test]
fn a_hand_written_empty_or_null_optional_pointer_is_not_reported() {
    let dir = custom_repo("hand");
    for (n, empty) in [(1, "Parent:"), (2, "Parent: null")] {
        write(
            dir.path(),
            &format!("docs/tasks/TASK-{n}-hand.md"),
            &format!("---\nStable-Id: 01HAND{n}\nStatus: Todo\nKind: bug\nOwner: me\n{empty}\n---\n# TASK-{n} — Hand\n\n## What\n\nx\n"),
        );
    }
    common::git(&dir, &["add", "-A"]);
    let report = run(dir.path(), &["check"]);
    let about_parent: Vec<_> = report["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"))
        .iter()
        .filter(|f| f["message"].as_str().unwrap_or_default().contains("Parent"))
        .collect();
    assert!(about_parent.is_empty(), "{about_parent:?}");
}

/// The declared status `Todo` is in both default vocabularies, yet `new`,
/// stage and `check` report nothing about `Status`.
#[test]
fn a_declared_status_in_the_default_vocabularies_is_clean_after_new() {
    let dir = custom_repo("todo");
    let (report, text) = new_staged(dir.path(), "task");
    assert!(header(&text).contains("Status: Todo"), "{text}");
    let findings = findings_on(dir.path(), report["path"].as_str().unwrap());
    let on_status: Vec<_> = findings
        .iter()
        .filter(|f| {
            f["message"]
                .as_str()
                .unwrap_or_default()
                .contains("'Status'")
        })
        .collect();
    assert!(on_status.is_empty(), "{on_status:?}");
}

/// The same word in a field that declares no values is still reported.
#[test]
fn the_declared_word_in_another_field_is_still_reported() {
    let dir = custom_repo("todo-elsewhere");
    let (report, _) = new_staged(dir.path(), "task");
    let path = report["path"].as_str().unwrap();
    let text = std::fs::read_to_string(dir.join(path)).unwrap();
    std::fs::write(
        dir.join(path),
        text.replace("\nOwner:\n", "\nOwner: Todo\n"),
    )
    .unwrap();
    common::git(&dir, &["add", "--", path]);
    let findings = findings_on(dir.path(), path);
    assert!(
        findings.iter().any(|f| f["rule"] == "field.quality"
            && f["message"]
                .as_str()
                .unwrap()
                .contains("'Owner' is Placeholder")),
        "{findings:?}"
    );
}

#[test]
fn doctor_names_a_declared_value_in_a_default_vocabulary_at_info() {
    let dir = custom_repo("doctor");
    let report = run(dir.path(), &["doctor"]);
    let info: Vec<&serde_json::Value> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["check"] == "declared-value-vocabulary")
        .collect();
    assert_eq!(info.len(), 1, "{report}");
    assert_eq!(info[0]["status"], "info", "{report}");
    let message = info[0]["message"].as_str().unwrap();
    assert!(
        message.contains("'task'") && message.contains("'Todo'"),
        "{message}"
    );
    assert_ne!(report["status"], "info", "{report}");
}

fn doctor_checks(config: &str) -> (serde_json::Value, Vec<serde_json::Value>) {
    let dir = repo("doctor-vocab");
    write(dir.path(), ".urzua/config.yaml", config);
    std::fs::create_dir_all(dir.join("docs/t")).unwrap();
    let report = run(dir.path(), &["doctor"]);
    let checks = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["check"] == "declared-value-vocabulary")
        .cloned()
        .collect();
    (report, checks)
}

/// A type that lists its own declared status under `statuses.placeholders`
/// and `statuses.pending` contradicts itself: `warn`, naming both.
#[test]
fn doctor_warns_when_a_type_lists_its_own_status_as_a_placeholder_or_pending() {
    let (report, checks) = doctor_checks(
        "schema_version: 2\nrecord_types:\n  t:\n    dir: docs/t\n    required_fields: [Status]\n    statuses:\n      values: [Draft, Done]\n      placeholders: [Draft]\n      pending: [Draft]\n",
    );
    assert_eq!(checks.len(), 1, "{report}");
    assert_eq!(checks[0]["status"], "warn", "{report}");
    let message = checks[0]["message"].as_str().unwrap();
    assert!(
        message.contains("'Draft'")
            && message.contains("`statuses.values` (line 7)")
            && message.contains("`statuses.placeholders` (line 8)")
            && message.contains("`statuses.pending` (line 9)"),
        "{message}"
    );
}

/// A value a type declares under `field_values` is walked too.
#[test]
fn doctor_names_a_field_values_entry_in_a_default_vocabulary() {
    let (report, checks) = doctor_checks(
        "schema_version: 2\nrecord_types:\n  t:\n    dir: docs/t\n    required_fields: [Kind]\n    known_fields: [Kind]\n    field_values:\n      Kind: [feature, tbd]\n",
    );
    assert_eq!(checks.len(), 1, "{report}");
    assert_eq!(checks[0]["status"], "info", "{report}");
    let message = checks[0]["message"].as_str().unwrap();
    assert!(
        message.contains("'Kind'") && message.contains("'tbd'"),
        "{message}"
    );
}

fn status_repo(label: &str, statuses: &str) -> common::TempDir {
    let dir = repo(label);
    write(
        dir.path(),
        ".urzua/config.yaml",
        &format!(
            "schema_version: 2\nrecord_types:\n  item:\n    dir: docs/items\n    prefix: ITEM\n    header_shape: yaml-frontmatter\n    required_fields: [Status]\n    statuses:\n{statuses}rules:\n  status.transition-allowed: error\n  status.undeclared-value: error\n"
        ),
    );
    std::fs::create_dir_all(dir.join("docs/items")).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "config"]);
    dir
}

/// `urzua new` starts at the first of `statuses.initial`, says so in
/// `status_from`, and `check --base` finds the new record's status allowed.
#[test]
fn new_starts_at_the_declared_initial_status_and_says_where_it_came_from() {
    let dir = status_repo(
        "initial",
        "      values: [Open, Done]\n      initial: [Done]\n      transitions:\n        Done: [Open]\n",
    );
    let (report, text) = new_staged(dir.path(), "item");
    assert!(header(&text).contains("Status: Done"), "{text}");
    assert_eq!(
        report["status_from"]["source"], "statuses.initial[0]",
        "{report}"
    );
    assert_eq!(report["status_from"]["value"], "Done", "{report}");
    assert_eq!(
        report["status_from"]["other_initial"],
        serde_json::json!([]),
        "{report}"
    );
    let check = run(dir.path(), &["check", "--base", "HEAD"]);
    let on_status: Vec<_> = check["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("{check}"))
        .iter()
        .filter(|f| {
            f["rule"]
                .as_str()
                .unwrap_or_default()
                .starts_with("status.")
        })
        .collect();
    assert!(on_status.is_empty(), "{on_status:?}");
    // The rule does examine the new record: the first value, not initial, is reported.
    let path = report["path"].as_str().unwrap();
    std::fs::write(dir.join(path), text.replace("Status: Done", "Status: Open")).unwrap();
    common::git(&dir, &["add", "--", path]);
    let check = run(dir.path(), &["check", "--base", "HEAD"]);
    assert!(
        check["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["rule"] == "status.transition-allowed"),
        "{check}"
    );
}

/// Several initial states: the first is written and the others are listed.
#[test]
fn new_with_several_initial_states_writes_the_first_and_lists_the_rest() {
    let dir = status_repo(
        "several",
        "      values: [Open, Draft, Done]\n      initial: [Draft, Open]\n      transitions:\n        Draft: [Done]\n        Open: [Done]\n",
    );
    let (report, text) = new_staged(dir.path(), "item");
    assert!(header(&text).contains("Status: Draft"), "{text}");
    assert_eq!(
        report["status_from"]["other_initial"],
        serde_json::json!(["Open"]),
        "{report}"
    );
}

/// A type declaring no `initial` keeps the first of `values`.
#[test]
fn new_without_initial_starts_at_the_first_value() {
    let dir = status_repo("no-initial", "      values: [Open, Done]\n");
    let (report, text) = new_staged(dir.path(), "item");
    assert!(header(&text).contains("Status: Open"), "{text}");
    assert_eq!(
        report["status_from"]["source"], "statuses.values[0]",
        "{report}"
    );
}

/// A required pointer field left empty is still reported, by `field.quality`.
#[test]
fn a_required_pointer_left_empty_is_still_reported() {
    let dir = repo("required-pointer");
    write(
        dir.path(),
        ".urzua/config.yaml",
        "schema_version: 2\nrecord_types:\n  task:\n    dir: docs/tasks\n    prefix: TASK\n    header_shape: yaml-frontmatter\n    required_fields: [Parent]\n    pointer_fields: [Parent]\nrules:\n  field.quality: error\n  header.pointer-field-clean: warn\n",
    );
    std::fs::create_dir_all(dir.join("docs/tasks")).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "config"]);
    let (report, _) = new_staged(dir.path(), "task");
    let findings = findings_on(dir.path(), report["path"].as_str().unwrap());
    assert!(
        findings.iter().any(|f| f["rule"] == "field.quality"
            && f["message"].as_str().unwrap().contains("'Parent' is empty")),
        "{findings:?}"
    );
}

/// The next action names required fields as required and optional ones as
/// optional, with what an empty `Expires` and the permanence fields mean.
#[test]
fn the_next_action_separates_required_from_optional_fields() {
    let dir = repo("waiver-next");
    write(
        dir.path(),
        ".urzua/config.yaml",
        "schema_version: 2\nrecord_types:\n  waiver:\n    dir: docs/waiver\n    prefix: WAIVER\n    role: suppression\n    header_shape: yaml-frontmatter\n    required_fields: [Rule, Scope, Reason]\n    known_fields: [Expires, Category]\n    effective_requires: [Reason]\n    permanent:\n      - rule: field.quality\n        reason_field: Category\n        categories:\n          - {name: perf}\n",
    );
    write(
        dir.path(),
        ".urzua/templates/waiver.md",
        "---\nRule: rule.id\nScope: a path\nReason: why\nExpires: YYYY-MM-DD\nCategory: a declared reason\n---\n# NNNN — Title\n",
    );
    std::fs::create_dir_all(dir.join("docs/waiver")).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "config"]);
    let report = run(dir.path(), &["new", "waiver", "w", "--by", "tester"]);
    let reason = report["next_action_reason"]
        .as_str()
        .unwrap_or_else(|| panic!("{report}"));
    assert!(
        reason.contains("fill the required Rule, Scope, Reason"),
        "{reason}"
    );
    assert!(
        reason.contains(
            "the optional Expires (the waiver takes no effect while Expires is present and empty"
        ),
        "{reason}"
    );
    assert!(
        reason.contains("Category (read only for a waiver without Expires"),
        "{reason}"
    );
}

const OPTIONS_CONFIG: &str = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Kind, Phase, Level]
    statuses:
      values: [Todo, Done]
";

const OPTIONS_TEMPLATE: &str = "---
Status: Done | Todo
Kind: feature | fix
Phase: the phase number this belongs to
Level: high or low | P1 | P2
---
# NNNN — Title

## What

x
";

/// A template line listing single-token options drafts its first option in any
/// field, a prose line stays empty, and the status keeps the type's initial.
#[test]
fn a_template_line_listing_options_drafts_its_first_option_in_any_field() {
    let dir = repo("options");
    write(dir.path(), ".urzua/config.yaml", OPTIONS_CONFIG);
    write(dir.path(), ".urzua/templates/task.md", OPTIONS_TEMPLATE);
    std::fs::create_dir_all(dir.join("docs/tasks")).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "config"]);
    let (report, text) = new_staged(dir.path(), "task");
    let head = &format!("\n{}\n", header(&text));
    assert!(head.contains("\nKind: feature\n"), "{text}");
    assert!(head.contains("\nStatus: Todo\n"), "{text}");
    assert!(head.contains("\nPhase:\n"), "{text}");
    assert!(head.contains("\nLevel:\n"), "{text}");
    let fields: Vec<String> = to_fill_entries(&report)
        .iter()
        .map(|e| e["field"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(fields, ["Phase", "Level"], "{report}");
}

/// A milestone drafted in this repository starts at the template's first
/// priority, so `schedule.require_priority` has nothing to report on it.
#[test]
fn a_milestone_drafted_here_starts_at_the_templates_first_priority() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let dir = repo("own-milestone");
    for rel in [".urzua/config.yaml", ".urzua/templates/milestone.md"] {
        write(
            dir.path(),
            rel,
            &std::fs::read_to_string(root.join(rel)).unwrap(),
        );
    }
    std::fs::create_dir_all(dir.join("docs/milestones")).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "config"]);
    let (_, text) = new_staged(dir.path(), "milestone");
    assert!(header(&text).contains("\nPriority: P2\n"), "{text}");
}

fn options_repo(label: &str, config: &str, template: &str) -> common::TempDir {
    let dir = repo(label);
    write(dir.path(), ".urzua/config.yaml", config);
    write(dir.path(), ".urzua/templates/task.md", template);
    std::fs::create_dir_all(dir.join("docs/tasks")).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "config"]);
    dir
}

fn header_of_new(dir: &Path) -> String {
    let (_, text) = new_staged(dir, "task");
    format!("\n{}\n", header(&text))
}

const MISMATCH_CONFIG: &str = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Priority]
    statuses:
      values: [Todo, Done]
rules:
  header.scaffold-mismatch: warn
";

const PRIORITY_TEMPLATE: &str = "---
Status: Todo | Done
Priority: P2 | P0 | P1
---
# NNNN — Title

## What

x
";

/// An option default is a starting value: changing it is not a departure from
/// the scaffold `check --base` compares a new record against.
#[test]
fn changing_an_option_default_is_no_scaffold_mismatch() {
    let dir = options_repo("mismatch", MISMATCH_CONFIG, PRIORITY_TEMPLATE);
    common::git(&dir, &["branch", "base"]);
    let (report, text) = new_staged(dir.path(), "task");
    assert!(header(&text).contains("Priority: P2"), "{text}");
    let path = report["path"].as_str().unwrap();
    write(
        dir.path(),
        path,
        &text.replace("Priority: P2", "Priority: P1"),
    );
    common::git(&dir, &["add", "--", path]);
    let report = run(dir.path(), &["check", "--base", "base"]);
    let mismatches: Vec<&serde_json::Value> = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "header.scaffold-mismatch")
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:?}");
}

/// A decided field (the status, a relation role's field, a field a status rule
/// requires) never takes a template option, whatever the configuration declares.
#[test]
fn a_decided_field_never_takes_a_template_option() {
    let config = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Deciders, Embodiment, Priority]
    statuses:
      values: [Draft, Accepted]
      require:
        - {when: [Accepted], fields: [Deciders]}
";
    let template = "---
Status: Accepted | Draft
Deciders: tester | other
Embodiment: Verified | Specified
Priority: P2 | P1
---
# NNNN — Title

## What

x
";
    let dir = options_repo("decided", config, template);
    let head = header_of_new(dir.path());
    assert!(head.contains("\nStatus: Draft\n"), "{head}");
    assert!(head.contains("\nDeciders:\n"), "{head}");
    assert!(head.contains("\nEmbodiment:\n"), "{head}");
    assert!(head.contains("\nPriority: P2\n"), "{head}");

    let no_statuses = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status]
";
    let dir = options_repo("no-statuses", no_statuses, template);
    assert!(
        header_of_new(dir.path()).contains("\nStatus:\n"),
        "a required status with no statuses block stays empty"
    );
    let known_only = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    known_fields: [Status]
";
    let dir = options_repo("known-only", known_only, template);
    assert!(
        header_of_new(dir.path()).contains("\nStatus:\n"),
        "a status field only the template lists stays empty"
    );
}

/// A declared vocabulary decides: a first option outside it is not taken.
#[test]
fn a_first_option_outside_the_declared_vocabulary_is_not_taken() {
    let config = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Kind, Size]
    field_values:
      Kind: [fix, feature]
      Size: [s, m]
    statuses:
      values: [Todo, Done]
";
    let template = "---
Status: Todo | Done
Kind: chore | fix
Size: s | m
---
# NNNN — Title

## What

x
";
    let dir = options_repo("vocab", config, template);
    let (report, text) = new_staged(dir.path(), "task");
    let head = format!("\n{}\n", header(&text));
    assert!(head.contains("\nKind:\n"), "{head}");
    assert!(head.contains("\nSize: s\n"), "{head}");
    let fields: Vec<&str> = report["to_fill"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["field"].as_str().unwrap())
        .collect();
    assert_eq!(fields, ["Kind"], "{report}");
}

/// Template text is not an option: a blank, a placeholder word, an angle
/// bracketed or backticked token, or a `NNNN` reference anywhere in the line
/// leaves the field empty. `N/A` and a bare `RFC-N` are values the engine has
/// no notion of as placeholders.
#[test]
fn a_line_with_template_text_in_it_is_not_a_list_of_options() {
    let config = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [A, B, C, D, E, F, G, H, K]
    statuses:
      values: [Todo, Done]
";
    let template = "---
Status: Todo | Done
A: -- | x
B: TBD | x
C: <value> | other
D: `a` | `b`
E: RFC-NNNN | ADR-NNNN
F: x | TBD
G: N/A | x
H: RFC-N | ADR-N
K: <a | b>
---
# NNNN — Title

## What

x
";
    let dir = options_repo("placeholders", config, template);
    let head = header_of_new(dir.path());
    for f in ["A", "B", "C", "D", "E", "F", "K"] {
        assert!(head.contains(&format!("\n{f}:\n")), "{f}: {head}");
    }
    assert!(head.contains("\nG: N/A\n"), "{head}");
    assert!(head.contains("\nH: RFC-N\n"), "{head}");
}

/// `explain --types` names the fields `new` starts at an option.
#[test]
fn explain_types_reports_the_option_defaults() {
    let dir = options_repo("explain", MISMATCH_CONFIG, PRIORITY_TEMPLATE);
    let report = run(dir.path(), &["explain", "--types", "--full"]);
    let task = report["types"]
        .as_array()
        .and_then(|t| t.iter().find(|t| t["name"] == "task"))
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(
        task["template"]["option_defaults"],
        serde_json::json!([{"field": "Priority", "value": "P2"}]),
        "{task}"
    );
}

/// The type's own pending words are template text too: an option the type
/// declares pending is no starting value.
#[test]
fn a_declared_pending_word_is_not_an_option() {
    let config = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [F, G]
    statuses:
      values: [Todo, Done]
      pending: [awaiting]
";
    let template = "---
Status: Todo | Done
F: awaiting | done
G: done | awaiting
---
# NNNN — Title

## What

x
";
    let dir = options_repo("pending", config, template);
    let head = header_of_new(dir.path());
    assert!(head.contains("\nF:\n"), "{head}");
    assert!(head.contains("\nG:\n"), "{head}");
}

/// A status rule that requires a field at the status the record starts at does
/// not make it decided; one that requires it only at a later status does.
#[test]
fn a_field_required_at_the_starting_status_keeps_its_default() {
    let config = "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Priority, Deciders]
    statuses:
      values: [Todo, Done, Accepted]
      initial: [Todo]
      transitions:
        Todo: [Done]
        Done: [Accepted]
      require:
        - {when: [Todo, Done], fields: [Priority]}
        - {when: [Accepted], fields: [Deciders]}
";
    let template = "---
Status: Todo | Done
Priority: P2 | P1
Deciders: tester | other
---
# NNNN — Title

## What

x
";
    let dir = options_repo("require-entry", config, template);
    let head = header_of_new(dir.path());
    assert!(head.contains("\nPriority: P2\n"), "{head}");
    assert!(head.contains("\nDeciders:\n"), "{head}");
}

fn rule_repo(label: &str, rules: &str) -> common::TempDir {
    let config = format!(
        "schema_version: 2
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Kind, Reviewer, Owner]
    field_values:
      Kind: [chore, feature]
    statuses:
      values: [Todo, Done]
{rules}"
    );
    let template = "---
Status: Todo | Done
Kind: chore | feature
Reviewer: alice | bob
Owner: carol | dave
---
# NNNN — Title

## What

x
";
    options_repo(label, &config, template)
}

/// A `forbid` rule with an empty `when` applies at every status, the starting
/// one included, so the field it names must start empty.
#[test]
fn a_field_forbidden_at_every_status_starts_empty() {
    let dir = rule_repo(
        "forbid-any",
        "      forbid:
        - {when_field: {Kind: [chore]}, fields: [Reviewer]}
",
    );
    let head = header_of_new(dir.path());
    assert!(head.contains("\nKind: chore\n"), "{head}");
    assert!(head.contains("\nReviewer:\n"), "{head}");
    assert!(head.contains("\nOwner: carol\n"), "{head}");
}

/// A `require` rule with only a `when_field` applies at every status too, so it
/// does not make its field one decided later.
#[test]
fn a_field_required_by_a_when_field_rule_alone_keeps_its_default() {
    let dir = rule_repo(
        "require-any",
        "      require:
        - {when_field: {Kind: [chore]}, fields: [Owner]}
",
    );
    let head = header_of_new(dir.path());
    assert!(head.contains("\nOwner: carol\n"), "{head}");
    assert!(head.contains("\nReviewer: alice\n"), "{head}");
}
