//! MILE-88: a decided record's `## Amendment` section is dated in the form the
//! repository declares. Judged on the file as it stands, so no `--base` is needed.

mod common;

const RULE: &str = "section.amendment-dated";

fn fixture(name: &str, status: &str, amendment: &str, rule: bool) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-amend-dated-{name}"));
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    let init = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(init.success());
    let rules = if rule {
        format!(
            "rules:\n  {RULE}:\n    level: error\n    decision_types: {{adr: [Accepted]}}\n    amendment_marker: ['^Amendment\\b']\n    appendable_sections: ['^Amendment \\(\\d{{4}}-\\d{{2}}-\\d{{2}}\\)']\n"
        )
    } else {
        "rules:\n  header.required-fields: error\n".to_string()
    };
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!(
            "schema_version: 2\n{rules}record_types:\n  adr:\n    dir: \"docs/adr\"\n    prefix: \"ADR\"\n    required_fields: [\"Status\"]\n    header_shape: \"yaml-frontmatter\"\n    statuses: {{values: [Proposed, Accepted], success: [Accepted], initial: [Proposed], transitions: {{Proposed: [Accepted]}}}}\n"
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("docs/adr/ADR-1-x.md"),
        format!(
            "---\nStatus: {status}\n---\n# 1 - X\n\n## Decision\n\nWe use a table.\n\n## {amendment}\n\nMore.\n"
        ),
    )
    .unwrap();
    let add = std::process::Command::new("git")
        .args(["add", "-A"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(add.success());
    dir
}

fn run(dir: &std::path::Path) -> serde_json::Value {
    let out = common::urzua()
        .arg("check")
        .arg("docs/")
        .current_dir(dir)
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("not JSON ({e}): {out:?}"))
}

fn found(v: &serde_json::Value) -> Vec<&serde_json::Value> {
    v["findings"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|f| f["rule"] == RULE)
        .collect()
}

#[test]
fn an_undated_amendment_in_an_accepted_adr_is_reported_without_a_base() {
    let dir = fixture("undated", "Accepted", "Amendment: wider", true);
    let report = run(&dir);
    let hits = found(&report);
    assert_eq!(hits.len(), 1, "{report}");
    assert_eq!(hits[0]["line"], 10);
    let ran = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .unwrap();
    assert_eq!(ran["status"], "ran");
    assert_eq!(ran["population"]["examined"], 1);
}

#[test]
fn a_dated_amendment_passes_and_is_counted() {
    let dir = fixture("dated", "Accepted", "Amendment (2026-11-20)", true);
    let report = run(&dir);
    assert!(found(&report).is_empty(), "{report}");
    let ran = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .unwrap();
    assert_eq!(ran["population"]["examined"], 1);
}

#[test]
fn an_undecided_adr_is_not_judged_and_the_rule_is_off_unless_declared() {
    let proposed = fixture("proposed", "Proposed", "Amendment: wider", true);
    let report = run(&proposed);
    assert!(found(&report).is_empty(), "{report}");
    let ran = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .unwrap();
    assert_eq!(ran["population"]["examined"], 0);
    let off = fixture("off", "Accepted", "Amendment: wider", false);
    let report = run(&off);
    assert!(found(&report).is_empty(), "{report}");
    let status = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .map(|r| r["status"].clone());
    assert_ne!(status, Some(serde_json::json!("ran")), "{report}");
}

#[test]
fn a_marker_that_matches_no_heading_is_a_warning_not_a_silent_pass() {
    let dir = fixture("unmatched", "Accepted", "Sketch (2026-11-20)", true);
    let report = run(&dir);
    assert!(found(&report).is_empty(), "{report}");
    let ran = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .unwrap();
    assert_eq!(ran["population"]["examined"], 1);
    assert_eq!(ran["population"]["matched_headings"], 0);
    let notice = report["notices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["subject"] == RULE)
        .unwrap_or_else(|| panic!("no notice: {report}"));
    assert_eq!(notice["severity"], "warning");
    assert!(
        notice["message"]
            .as_str()
            .unwrap()
            .contains("matched no heading in the 1 decided record"),
        "{notice}"
    );
}

#[test]
fn a_marker_that_matches_a_heading_raises_no_notice() {
    let dir = fixture("matched", "Accepted", "Amendment (2026-11-20)", true);
    let report = run(&dir);
    let ran = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .unwrap();
    assert_eq!(ran["population"]["matched_headings"], 1);
    let notices = report["notices"].as_array().cloned().unwrap_or_default();
    assert!(notices.iter().all(|n| n["subject"] != RULE), "{report}");
}
