//! `schedule.require_priority` and `schedule.max_in`: the rules
//! `schedule.priority-missing` and `schedule.priority-cap`, driven end to end
//! through the built binary.

mod common;

use serde_json::Value;
use std::path::Path;

const MISSING: &str = "schedule.priority-missing";
const CAP: &str = "schedule.priority-cap";

fn config(rules: &str, schedule: &str) -> String {
    format!(
        "schema_version: 2
rules:
  header.required-fields: error
{rules}record_types:
  milestone:
    dir: docs/milestones
    prefix: MILE
    required_fields: [Status]
    known_fields: [Priority]
    pointer_fields: []
    narrative_fields: []
    schedule: {schedule}
    statuses:
      values: [Planned, Active, Done, WontDo]
      success: [Done]
      failure: [WontDo]
  note:
    dir: docs/notes
    prefix: NOTE
    required_fields: [Status]
    known_fields: [Priority]
    pointer_fields: []
    narrative_fields: []
    statuses:
      values: [Open, Closed]
      success: [Closed]
"
    )
}

fn repo(
    name: &str,
    config: &str,
    milestones: &[(u32, &str)],
    notes: &[(u32, &str)],
) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-sched-prio-{name}"));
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

fn run(dir: &Path) -> (Option<i32>, String, Value) {
    let out = common::urzua()
        .arg("check")
        .current_dir(dir)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    let v = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (out.status.code(), text, v)
}

fn findings<'a>(v: &'a Value, rule: &str) -> Vec<&'a Value> {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == rule)
        .collect()
}

fn population(v: &Value, rule: &str) -> Option<Value> {
    v["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == rule)
        .map(|r| r["population"].clone())
}

const REQUIRE: &str =
    "{priority: Priority, priority_order: [P0, P1], require_priority: [Planned, Active]}";
const CAPPED: &str = "{priority: Priority, priority_order: [P0, P1], max_in: {P0: 2}}";

#[test]
fn a_listed_status_without_a_real_priority_is_a_finding_in_each_field_state() {
    let dir = repo(
        "missing",
        &config("", REQUIRE),
        &[
            (1, "Status: Planned\nPriority: P0\n"),
            (2, "Status: Planned\n"),
            (3, "Status: Planned\nPriority:\n"),
            (4, "Status: Active\nPriority: TBD\n"),
            (5, "Status: Active\nPriority: pending\n"),
            (6, "Status: Done\n"),
            (7, "Status: Planned\nPriority: P7\n"),
        ],
        &[(1, "Status: Open\n")],
    );
    let (_, text, v) = run(&dir);
    let f = findings(&v, MISSING);
    let files: Vec<&str> = f.iter().map(|x| x["file"].as_str().unwrap()).collect();
    assert_eq!(
        files,
        [
            "docs/milestones/MILE-2-m.md",
            "docs/milestones/MILE-3-m.md",
            "docs/milestones/MILE-4-m.md",
            "docs/milestones/MILE-5-m.md"
        ],
        "{text}"
    );
    assert!(f.iter().all(|x| x["severity"] == "warning"), "{text}");
    let messages: Vec<&str> = f.iter().map(|x| x["message"].as_str().unwrap()).collect();
    assert!(
        messages[0].contains("missing") && messages[1].contains("blank"),
        "{messages:?}"
    );
    assert!(messages[2].contains("placeholder"), "{messages:?}");
    assert!(messages[3].contains("pending"), "{messages:?}");
    let p = population(&v, MISSING).unwrap();
    assert_eq!(p["examined"], 6, "{p}");
}

#[test]
fn absent_keys_examine_nothing() {
    let dir = repo(
        "off",
        &config("", "{priority: Priority}"),
        &[(1, "Status: Planned\n")],
        &[],
    );
    let (code, text, v) = run(&dir);
    assert_eq!(code, Some(0), "{text}");
    assert!(
        findings(&v, MISSING).is_empty() && findings(&v, CAP).is_empty(),
        "{text}"
    );
    for rule in [MISSING, CAP] {
        let entry = v["rules_executed"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["rule"] == rule)
            .unwrap_or_else(|| panic!("{rule} is not reported: {text}"));
        assert_eq!(entry["status"], "not-enabled", "{rule}: {text}");
    }
}

#[test]
fn a_run_over_no_listed_record_reports_an_empty_population() {
    let dir = repo("none", &config("", REQUIRE), &[(1, "Status: Done\n")], &[]);
    let (_, text, v) = run(&dir);
    assert!(findings(&v, MISSING).is_empty(), "{text}");
    let p = population(&v, MISSING).expect(&text);
    assert_eq!(p["examined"], 0, "{p}");
    assert_eq!(p["eligible"], 1, "{p}");
}

#[test]
fn more_open_records_than_the_cap_is_one_finding_naming_count_cap_and_records() {
    let dir = repo(
        "cap",
        &config("", CAPPED),
        &[
            (1, "Status: Planned\nPriority: P0\n"),
            (2, "Status: Active\nPriority: P0\n"),
            (3, "Status: Planned\nPriority: P0\n"),
            (4, "Status: Done\nPriority: P0\n"),
            (5, "Status: WontDo\nPriority: P0\n"),
            (6, "Status: Planned\nPriority: P1\n"),
        ],
        &[],
    );
    let (_, text, v) = run(&dir);
    let f = findings(&v, CAP);
    assert_eq!(f.len(), 1, "{text}");
    assert_eq!(f[0]["severity"], "warning", "{text}");
    let m = f[0]["message"].as_str().unwrap();
    assert!(
        m.contains("3") && m.contains("cap of 2") && m.contains("P0"),
        "{m}"
    );
    for id in ["MILE-1", "MILE-2", "MILE-3"] {
        assert!(m.contains(id), "{m}");
    }
    for id in ["MILE-4", "MILE-5", "MILE-6"] {
        assert!(!m.contains(id), "{m}");
    }
    let p = population(&v, CAP).unwrap();
    assert_eq!(p["examined"], 3, "{p}");
}

#[test]
fn a_count_at_the_cap_is_clean() {
    let dir = repo(
        "atcap",
        &config("", CAPPED),
        &[
            (1, "Status: Planned\nPriority: P0\n"),
            (2, "Status: Active\nPriority: P0\n"),
            (3, "Status: Done\nPriority: P0\n"),
        ],
        &[],
    );
    let (_, text, v) = run(&dir);
    assert!(findings(&v, CAP).is_empty(), "{text}");
    assert_eq!(population(&v, CAP).unwrap()["examined"], 2, "{text}");
}

#[test]
fn a_rules_entry_sets_another_level() {
    let dir = repo(
        "level",
        &config(&format!("  {MISSING}: error\n"), REQUIRE),
        &[(1, "Status: Planned\n")],
        &[],
    );
    let (code, text, v) = run(&dir);
    assert_eq!(findings(&v, MISSING)[0]["severity"], "error", "{text}");
    assert_eq!(code, Some(1), "{text}");
}

#[test]
fn a_bad_declaration_is_refused_at_load_naming_the_key() {
    for (schedule, wants) in [
        (
            "{priority: Priority, require_priority: [Nope]}",
            "`require_priority` lists 'Nope'",
        ),
        (
            "{priority: Priority, priority_order: [P0], max_in: {P9: 1}}",
            "`max_in` names 'P9'",
        ),
        (
            "{priority: Priority, priority_order: [P0], max_in: {P0: 0}}",
            "`max_in` caps 'P0' at 0",
        ),
        (
            "{priority: Priority, priority_order: [P0], max_in: {P0: -1}}",
            "`max_in` caps 'P0' at -1",
        ),
        (
            "{target: Priority, require_priority: [Planned]}",
            "`require_priority` needs `priority`",
        ),
        (
            "{target: Priority, max_in: {P0: 1}}",
            "`max_in` needs `priority`",
        ),
        (
            "{priority: Priority, max_in: {P0: 1}}",
            "`max_in` needs `priority_order`",
        ),
        (
            "{priority: Priority, require_priority: []}",
            "`require_priority` is empty",
        ),
        (
            "{priority: Priority, priority_order: [P0], max_in: {}}",
            "`max_in` is empty",
        ),
    ] {
        let dir = repo("refused", &config("", schedule), &[], &[]);
        let (code, text, _) = run(&dir);
        assert_eq!(code, Some(2), "{schedule}: {text}");
        assert!(text.contains(wants), "{schedule}: {text}");
    }

    let unfinished = config(
        "",
        "{priority: Priority, priority_order: [P0], max_in: {P0: 1}}",
    )
    .replace("      success: [Done]\n      failure: [WontDo]\n", "");
    let dir = repo("unfinished", &unfinished, &[], &[]);
    let (code, text, _) = run(&dir);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("`max_in` needs `statuses`"), "{text}");
}

// Verifies: BUG-304
#[test]
fn an_unreadable_statuses_block_is_named_not_the_schedule_that_reads_it() {
    let text = config("", "{priority: Priority, require_priority: [Planned]}");
    let text = text.replacen("      failure: [WontDo]", "      failures: [WontDo]", 1);
    let dir = repo("unreadable-statuses", &text, &[], &[]);
    let (code, _, report) = run(&dir);
    let error = report["error"].as_str().unwrap();
    assert_eq!(code, Some(2), "{report}");
    assert!(error.contains("failures"), "{error}");
    assert!(!error.contains("schedule"), "{error}");
}
