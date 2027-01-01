//! `urzua init` on existing records proposes `statuses.values` from the
//! statuses it read (`MILE-442`, `SPEC-5`).
//!
//! Verifies: SPEC-5

mod common;

use serde_json::{json, Value};
use std::path::Path;

fn adopt(label: &str, records: &[(&str, &str)]) -> (common::TempDir, Value) {
    let dir = common::TempDir::new(&format!("urzua-init-statuses-{label}"));
    common::git(&dir, &["init", "-q"]);
    for (rel, header) in records {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("{header}# A title\n")).unwrap();
    }
    common::git(&dir, &["add", "-A"]);
    let report = run(dir.path(), &["init"]);
    assert_eq!(report["status"], "ok", "{report}");
    (dir, report)
}

fn run(dir: &Path, args: &[&str]) -> Value {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    assert!(out.stderr.is_empty(), "{args:?} wrote on stderr");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn written(dir: &Path) -> Value {
    let text = std::fs::read_to_string(dir.join(".urzua/config.yaml")).unwrap();
    yaml_serde::from_str(&text).unwrap()
}

fn findings(report: &Value, rule: &str) -> Vec<String> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == rule)
        .map(|f| f["file"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_statuses_read_are_proposed_and_what_accepted_means_is_left_to_the_person() {
    let (dir, report) = adopt(
        "values",
        &[
            ("docs/adr/ADR-1-a.md", "---\nStatus: Accepted\n---\n"),
            ("docs/adr/ADR-2-b.md", "---\nStatus: Proposed\n---\n"),
            ("docs/adr/ADR-3-c.md", "---\nStatus: Accepted\n---\n"),
            ("docs/adr/ADR-4-d.md", "---\nDate: 2026-01-01\n---\n"),
            ("docs/adr/ADR-5-e.md", "---\nStatus:\n---\n"),
            (
                "docs/adr/ADR-6-f.md",
                "---\nStatus: Superseded by ADR-3\n---\n",
            ),
        ],
    );
    let adr = &report["proposed"][0];
    assert_eq!(adr["statuses"]["values"], json!(["Accepted", "Proposed"]));
    assert_eq!(
        adr["statuses"]["records_without"],
        json!(["docs/adr/ADR-4-d.md", "docs/adr/ADR-5-e.md"])
    );
    assert_eq!(
        adr["statuses"]["not_proposed"],
        json!([{"value": "Superseded by ADR-3", "files": ["docs/adr/ADR-6-f.md"]}])
    );
    let notes = adr["notes"].to_string();
    assert!(notes.contains("statuses.success"), "{notes}");

    // Exactly the values: nothing says which of them is accepted.
    let config = written(dir.path());
    assert_eq!(
        config["record_types"]["adr"]["statuses"],
        json!({"values": ["Accepted", "Proposed"]})
    );
    assert_eq!(config["rules"]["status.undeclared-value"], "warn");
    common::git(&dir, &["add", "-A"]);
    let check = run(dir.path(), &["check"]);
    assert_eq!(
        findings(&check, "status.undeclared-value"),
        ["docs/adr/ADR-6-f.md"]
    );
    let configured: Vec<&Value> = check["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"].as_str().unwrap().starts_with("config."))
        .collect();
    assert!(configured.is_empty(), "{configured:?}");
}

#[test]
fn statuses_that_differ_only_in_spelling_are_one_value_and_the_others_are_named() {
    let (dir, report) = adopt(
        "spelling",
        &[
            ("docs/adr/ADR-1-a.md", "---\nStatus: accepted\n---\n"),
            ("docs/adr/ADR-2-b.md", "---\nStatus: Accepted\n---\n"),
            ("docs/adr/ADR-3-c.md", "---\nStatus: Accepted\n---\n"),
            ("docs/adr/ADR-4-d.md", "---\nStatus: In Progress\n---\n"),
            ("docs/adr/ADR-5-e.md", "---\nStatus: in-progress\n---\n"),
        ],
    );
    let statuses = &report["proposed"][0]["statuses"];
    assert_eq!(statuses["values"], json!(["Accepted", "In Progress"]));
    assert_eq!(
        statuses["other_spellings"],
        json!([
            {"value": "Accepted", "written_as": "accepted", "files": ["docs/adr/ADR-1-a.md"]},
            {"value": "In Progress", "written_as": "in-progress", "files": ["docs/adr/ADR-5-e.md"]}
        ])
    );
    common::git(&dir, &["add", "-A"]);
    assert_eq!(
        findings(&run(dir.path(), &["check"]), "status.undeclared-value"),
        ["docs/adr/ADR-1-a.md", "docs/adr/ADR-5-e.md"]
    );
}

/// The rules read the field as it is declared, so a corpus that writes `status`
/// gets the values and no rule that would examine none of its records.
#[test]
fn a_field_written_in_another_case_is_read_and_its_rule_is_withheld() {
    let (dir, report) = adopt(
        "case",
        &[
            ("docs/adr/ADR-1-a.md", "---\nstatus: accepted\n---\n"),
            ("docs/adr/ADR-2-b.md", "---\nstatus: proposed\n---\n"),
        ],
    );
    let adr = &report["proposed"][0];
    assert_eq!(adr["statuses"]["values"], json!(["accepted", "proposed"]));
    assert_eq!(adr["statuses"]["field"], "status");
    assert!(
        adr["notes"].to_string().contains("relation_fields"),
        "{adr}"
    );
    assert!(written(dir.path())["rules"]["status.undeclared-value"].is_null());
}

#[test]
fn a_type_whose_records_state_no_status_declares_none_and_names_them() {
    let (dir, report) = adopt(
        "none",
        &[
            ("docs/adr/ADR-1-a.md", "---\nDate: 2026-01-01\n---\n"),
            ("docs/adr/ADR-2-b.md", "---\nDate: 2026-01-01\n---\n"),
        ],
    );
    assert!(written(dir.path())["record_types"]["adr"]["statuses"].is_null());
    let statuses = &report["proposed"][0]["statuses"];
    assert_eq!(statuses["values"], json!([]));
    assert_eq!(statuses["records_without"].as_array().unwrap().len(), 2);
}

/// A record nobody could read is not one that states no status.
#[test]
fn a_record_that_could_not_be_read_is_named_apart_from_one_with_no_status() {
    let dir = common::TempDir::new("urzua-init-statuses-unread");
    common::git(&dir, &["init", "-q"]);
    let adr = dir.path().join("docs/adr");
    std::fs::create_dir_all(&adr).unwrap();
    let write = |name: &str, bytes: &[u8]| std::fs::write(adr.join(name), bytes).unwrap();
    write("ADR-1-a.md", b"---\nStatus: Accepted\n---\n# A\n");
    write("ADR-2-b.md", b"---\nStatus: Accepted\n---\n# \xff\xfe\n");
    write("ADR-3-c.md", b"---\nStatus: [Accepted\n---\n# C\n");
    write("ADR-4-d.md", b"# D\n\nNo header.\n");
    common::git(&dir, &["add", "-A"]);
    let report = run(dir.path(), &["init"]);
    let adr = &report["proposed"][0];
    let statuses = &adr["statuses"];
    assert_eq!(statuses["values"], json!(["Accepted"]));
    assert_eq!(statuses["records_without"], json!(["docs/adr/ADR-4-d.md"]));
    let unread = statuses["records_unread"].as_array().unwrap();
    let files: Vec<&str> = unread.iter().filter_map(|u| u["file"].as_str()).collect();
    assert_eq!(files, ["docs/adr/ADR-2-b.md", "docs/adr/ADR-3-c.md"]);
    assert!(unread
        .iter()
        .all(|u| !u["why"].as_str().unwrap().is_empty()));
    let notes: Vec<&str> = adr["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n.as_str())
        .collect();
    let of = |needle: &str| *notes.iter().find(|n| n.contains(needle)).unwrap();
    assert!(!of("state no status").contains("ADR-2"), "{notes:?}");
    assert!(!of("state no status").contains("ADR-3"), "{notes:?}");
    for file in files {
        assert!(of("could not be read").contains(file), "{notes:?}");
    }
}
