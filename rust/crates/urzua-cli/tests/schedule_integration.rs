//! `MILE-410`: a type's declared `schedule` (`target`, `estimate`, `priority`,
//! `priority_order`), the rule `schedule.past-target` that reads the target,
//! and the order `urzua roadmap` gives records by it, driven end to end
//! through the built binary.

mod common;

use serde_json::Value;
use std::path::Path;

const RULE: &str = "schedule.past-target";
const AS_OF: &str = "2026-06-01";

fn config(rules: &str, schedule: &str) -> String {
    format!(
        "schema_version: 2
roadmap:
  pairs: [sequencing]
rules:
  header.required-fields: error
{rules}record_types:
  milestone:
    dir: docs/milestones
    prefix: MILE
    required_fields: [Status]
    known_fields: [Target, Estimate, Priority, Depends-on, Blocks]
    pointer_fields: [Depends-on, Blocks]
    narrative_fields: []
{schedule}    statuses:
      values: [Planned, Done, WontDo]
      success: [Done]
      failure: [WontDo]
  note:
    dir: docs/notes
    prefix: NOTE
    required_fields: [Status]
    known_fields: [Target]
    pointer_fields: []
    narrative_fields: []
    statuses:
      values: [Open, Closed]
      success: [Closed]
relation_pairs:
  - {{name: sequencing, forward: Depends-on, inverse: Blocks, reciprocity: none, cross_type: true, acyclic: true}}
"
    )
}

const SCHEDULE: &str = "    schedule: {target: Target, estimate: Estimate, priority: Priority}\n";

/// `(file, header)` records, milestones then notes.
fn repo(
    name: &str,
    config: &str,
    milestones: &[(u32, &str)],
    notes: &[(u32, &str)],
) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-schedule-{name}"));
    for d in [".urzua", "docs/milestones", "docs/notes"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    for (n, header) in milestones {
        std::fs::write(
            dir.join(format!("docs/milestones/MILE-{n}-m.md")),
            format!("---\n{header}---\n# {n} - m\n"),
        )
        .unwrap();
    }
    for (n, header) in notes {
        std::fs::write(
            dir.join(format!("docs/notes/NOTE-{n}-n.md")),
            format!("---\n{header}---\n# {n} - n\n"),
        )
        .unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    common::commit_all(&dir, 0);
    dir
}

fn check(dir: &Path) -> (Option<i32>, Value) {
    let out = common::urzua()
        .args(["--as-of", AS_OF, "check"])
        .current_dir(dir)
        .output()
        .unwrap();
    let v = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
    (out.status.code(), v)
}

fn findings<'a>(v: &'a Value, file: &str) -> Vec<&'a Value> {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == RULE && f["file"] == file)
        .collect()
}

fn population(v: &Value) -> Option<Value> {
    v["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .map(|r| r["population"].clone())
}

#[test]
fn a_past_target_on_a_record_that_is_not_done_is_reported_and_a_done_one_is_not() {
    let dir = repo(
        "past",
        &config("", SCHEDULE),
        &[
            (1, "Status: Planned\nTarget: 2026-05-01\n"),
            (2, "Status: Done\nTarget: 2026-05-01\n"),
            (3, "Status: WontDo\nTarget: 2026-05-01\n"),
            (4, "Status: Planned\nTarget: 2026-07-01\n"),
            (5, "Status: Planned\nTarget: 2026-06-01\n"),
        ],
        &[],
    );
    let (_, v) = check(&dir);
    let late = findings(&v, "docs/milestones/MILE-1-m.md");
    assert_eq!(late.len(), 1, "{v}");
    assert_eq!(late[0]["severity"], "info", "{late:?}");
    assert!(
        late[0]["message"].as_str().unwrap().contains("2026-05-01"),
        "{late:?}"
    );
    for n in 2..=5 {
        let file = format!("docs/milestones/MILE-{n}-m.md");
        assert!(findings(&v, &file).is_empty(), "MILE-{n}: {v}");
    }
}

#[test]
fn a_type_that_declares_no_schedule_is_not_examined_and_the_report_counts_what_was() {
    let dir = repo(
        "population",
        &config("", SCHEDULE),
        &[
            (1, "Status: Planned\nTarget: 2026-05-01\n"),
            (2, "Status: Planned\n"),
        ],
        &[(1, "Status: Open\nTarget: 2020-01-01\n")],
    );
    let (_, v) = check(&dir);
    assert!(
        findings(&v, "docs/notes/NOTE-1-n.md").is_empty(),
        "an undeclared type is not examined: {v}"
    );
    let population = population(&v).expect("the rule ran");
    assert_eq!(population["examined"], 1, "{population}");
    assert_eq!(population["eligible"], 2, "{population}");
}

#[test]
fn a_configuration_declaring_no_schedule_target_does_not_run_the_rule() {
    let dir = repo(
        "none",
        &config("", "    schedule: {priority: Priority}\n"),
        &[(1, "Status: Planned\nTarget: 2026-05-01\n")],
        &[],
    );
    let (code, v) = check(&dir);
    assert_eq!(code, Some(0), "{v}");
    let entry = v["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .unwrap_or_else(|| panic!("{RULE} absent: {v}"));
    assert_eq!(entry["status"], "not-enabled", "{entry}");
    assert!(
        findings(&v, "docs/milestones/MILE-1-m.md").is_empty(),
        "{v}"
    );
}

#[test]
fn a_malformed_target_is_a_finding_not_a_skip() {
    let dir = repo(
        "malformed",
        &config("", SCHEDULE),
        &[
            (1, "Status: Planned\nTarget: next spring\n"),
            (2, "Status: Planned\nTarget: 2026-02-30\n"),
            (3, "Status: Done\nTarget: soon\n"),
        ],
        &[],
    );
    let (_, v) = check(&dir);
    for n in 1..=3 {
        let file = format!("docs/milestones/MILE-{n}-m.md");
        let found = findings(&v, &file);
        assert_eq!(found.len(), 1, "MILE-{n}: {v}");
        assert!(
            found[0]["message"].as_str().unwrap().contains("YYYY-MM-DD")
                || found[0]["message"].as_str().unwrap().contains("calendar"),
            "{found:?}"
        );
    }
}

#[test]
fn the_level_is_configurable_and_off_removes_the_rule() {
    let milestones: &[(u32, &str)] = &[(1, "Status: Planned\nTarget: 2026-05-01\n")];
    for (level, severity) in [("warn", "warning"), ("error", "error")] {
        let dir = repo(
            level,
            &config(&format!("  {RULE}: {level}\n"), SCHEDULE),
            milestones,
            &[],
        );
        let (code, v) = check(&dir);
        let late = findings(&v, "docs/milestones/MILE-1-m.md");
        assert_eq!(late.len(), 1, "{level}: {v}");
        assert_eq!(late[0]["severity"], severity, "{level}: {late:?}");
        assert_eq!(
            code,
            Some(if level == "error" { 1 } else { 0 }),
            "{level}: {v}"
        );
    }
    let dir = repo(
        "off",
        &config(&format!("  {RULE}: off\n"), SCHEDULE),
        milestones,
        &[],
    );
    let (_, v) = check(&dir);
    assert!(
        findings(&v, "docs/milestones/MILE-1-m.md").is_empty(),
        "{v}"
    );
}

#[test]
fn a_schedule_naming_a_field_the_type_does_not_declare_is_refused_at_load() {
    for (schedule, wants) in [
        (
            "    schedule: {target: Due}\n",
            "neither `required_fields` nor `known_fields`",
        ),
        ("    schedule: {target: Status}\n", "the status field"),
        ("    schedule: {target: Depends-on}\n", "`pointer_fields`"),
        (
            "    schedule: {target: Target, estimate: Target}\n",
            "another key",
        ),
        ("    schedule: {priority_order: [P0]}\n", "needs `priority`"),
        (
            "    schedule: {priority: Priority, priority_order: [P0, P0]}\n",
            "twice",
        ),
        ("    schedule: {}\n", "declares nothing"),
    ] {
        let dir = repo("refused", &config("", schedule), &[], &[]);
        let out = common::urzua()
            .arg("check")
            .current_dir(&dir)
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.code(), Some(2), "{schedule}: {text}");
        assert!(text.contains(wants), "{schedule}: {text}");
    }
}

#[test]
fn a_target_needs_a_status_vocabulary_with_a_finishing_status() {
    let config = "schema_version: 2
record_types:
  milestone:
    dir: docs/milestones
    required_fields: [Status]
    known_fields: [Target]
    pointer_fields: []
    narrative_fields: []
    schedule: {target: Target}
";
    let dir = repo("nostatus", config, &[], &[]);
    let out = common::urzua()
        .arg("check")
        .current_dir(&dir)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.contains("`success` or `failure`"), "{text}");
}

fn roadmap(dir: &Path) -> Value {
    let out = common::urzua()
        .arg("roadmap")
        .current_dir(dir)
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
    assert_eq!(v["status"], "ok", "{v}");
    v["roadmap"].clone()
}

fn ids(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect()
}

const ORDERED: &str =
    "    schedule: {target: Target, estimate: Estimate, priority: Priority, priority_order: [High, Medium, Low]}\n";

#[test]
fn the_roadmap_orders_by_the_declared_priority_order_then_target_then_id() {
    let dir = repo(
        "order",
        &config("", ORDERED),
        &[
            (1, "Status: Planned\nPriority: Low\nTarget: 2026-01-01\n"),
            (2, "Status: Planned\nPriority: High\nTarget: 2026-09-01\n"),
            (3, "Status: Planned\nPriority: High\nTarget: 2026-03-01\n"),
            (4, "Status: Planned\nPriority: Urgent\nTarget: 2026-01-01\n"),
            (5, "Status: Planned\nPriority: Medium\n"),
            (6, "Status: Planned\n"),
            (7, "Status: Planned\nPriority: Medium\nTarget: 2026-02-01\n"),
            (8, "Status: Planned\nPriority: High\nTarget: 2026-03-01\n"),
        ],
        &[],
    );
    let r = roadmap(&dir);
    let want = [
        "MILE-3", "MILE-8", "MILE-2", "MILE-7", "MILE-5", "MILE-1", "MILE-4", "MILE-6",
    ];
    assert_eq!(ids(&r["ready"]), want, "{r}");
    assert_eq!(ids(&r["waves"][0]), want, "{r}");
    let keys: Vec<&str> = r["records"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        ["MILE-1", "MILE-2", "MILE-3", "MILE-4", "MILE-5", "MILE-6", "MILE-7", "MILE-8"],
        "the records map stays in natural order"
    );
}

#[test]
fn a_numeric_priority_sorts_ascending_when_no_order_is_declared() {
    let dir = repo(
        "numeric",
        &config("", SCHEDULE),
        &[
            (1, "Status: Planned\nPriority: 10\n"),
            (2, "Status: Planned\nPriority: 2\n"),
            (3, "Status: Planned\nPriority: high\n"),
            (4, "Status: Planned\nPriority: 1.5\n"),
            (5, "Status: Planned\n"),
        ],
        &[],
    );
    let r = roadmap(&dir);
    assert_eq!(
        ids(&r["ready"]),
        ["MILE-4", "MILE-2", "MILE-1", "MILE-3", "MILE-5"],
        "{r}"
    );
}

#[test]
fn the_target_breaks_a_priority_tie_with_a_missing_one_last() {
    let dir = repo(
        "target",
        &config("", SCHEDULE),
        &[
            (1, "Status: Planned\nPriority: 1\n"),
            (2, "Status: Planned\nPriority: 1\nTarget: 2026-12-01\n"),
            (3, "Status: Planned\nPriority: 1\nTarget: not a date\n"),
            (4, "Status: Planned\nPriority: 1\nTarget: 2026-03-01\n"),
        ],
        &[],
    );
    let r = roadmap(&dir);
    assert_eq!(
        ids(&r["ready"]),
        ["MILE-4", "MILE-2", "MILE-1", "MILE-3"],
        "{r}"
    );
}

#[test]
fn each_wave_is_ordered_and_a_record_reports_the_fields_its_type_declares() {
    let dir = repo(
        "waves",
        &config("", ORDERED),
        &[
            (1, "Status: Planned\nPriority: Low\n"),
            (2, "Status: Planned\nPriority: High\nTarget: 2026-04-01\nEstimate: 3d\nDepends-on: MILE-1\n"),
            (3, "Status: Planned\nPriority: High\nTarget: 2026-02-01\nDepends-on: MILE-1\n"),
        ],
        &[(1, "Status: Open\nTarget: 2026-01-01\n")],
    );
    let r = roadmap(&dir);
    assert_eq!(ids(&r["waves"][1]), ["MILE-3", "MILE-2"], "{r}");
    let two = &r["records"]["MILE-2"];
    assert_eq!(two["target"], "2026-04-01", "{two}");
    assert_eq!(two["estimate"], "3d", "{two}");
    assert_eq!(two["priority"], "High", "{two}");
    let three = &r["records"]["MILE-3"];
    assert!(
        three["estimate"].is_null() && three.get("estimate").is_some(),
        "{three}"
    );
}

#[test]
fn a_type_that_declares_no_schedule_keeps_the_natural_order_and_carries_no_schedule_keys() {
    let dir = repo(
        "plain",
        &config("", ""),
        &[
            (10, "Status: Planned\nPriority: 1\n"),
            (2, "Status: Planned\nPriority: 9\n"),
        ],
        &[],
    );
    let r = roadmap(&dir);
    assert_eq!(ids(&r["ready"]), ["MILE-2", "MILE-10"], "{r}");
    assert!(r["records"]["MILE-2"].get("priority").is_none(), "{r}");
}

#[test]
fn records_of_types_with_different_priority_orders_sort_by_each_ones_own_rank() {
    let base = config(
        "",
        "    schedule: {target: Target, priority: Priority, priority_order: [High, Medium, Low]}\n",
    );
    let note = "    known_fields: [Target]\n    pointer_fields: []\n    narrative_fields: []\n";
    assert!(base.contains(note));
    let cfg = base.replace(
        note,
        "    known_fields: [Target, Priority]\n    pointer_fields: []\n    narrative_fields: []\n    schedule: {priority: Priority, priority_order: [Low, High]}\n",
    );
    let dir = repo(
        "cross-type",
        &cfg,
        &[
            (1, "Status: Planned\nPriority: High\n"),
            (2, "Status: Planned\nPriority: Low\n"),
            (3, "Status: Planned\nDepends-on: NOTE-1, NOTE-2\n"),
        ],
        &[
            (1, "Status: Open\nPriority: Low\n"),
            (2, "Status: Open\nPriority: High\n"),
        ],
    );
    let r = roadmap(&dir);
    let want = ["MILE-1", "NOTE-1", "NOTE-2", "MILE-2"];
    assert_eq!(ids(&r["ready"]), want, "{r}");
    assert_eq!(ids(&r["waves"][0]), want, "{r}");
}
