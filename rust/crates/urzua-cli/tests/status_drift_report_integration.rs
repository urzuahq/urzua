//! Milestone 414: `check` restricted to the status rules reports each drifted
//! record as separate JSON fields, and says how many records it examined when
//! nothing drifted. Each case runs the real binary over a scratch repository.

mod common;

use std::path::Path;
use std::process::Command;

const RULES: &str = "status.delivery-agreement,claim.status-agreement";

const CONFIG: &str = "schema_version: 2
embodiment:
  drift: Stale
  tiers:
    - {state: Proven, evidence: test, claims_built: true}
    - {state: Built, evidence: code, claims_built: true}
    - {state: Described, evidence: spec}
  none: Untouched
rules:
  status.delivery-agreement: error
  claim.status-agreement:
    level: error
    claim_paths: [\".changeset\"]
    closed_statuses: [\"Done\"]
    closes: closes
record_types:
  milestone:
    dir: \"docs/milestones\"
    prefix: \"MILE\"
    required_fields: [\"Status\"]
    known_fields: [\"Realized-by\"]
    header_shape: \"yaml-frontmatter\"
    statuses:
      values: [Planned, Done]
      success: [Done]
      delivery:
        delivered_tiers: [Built, Proven]
        unevidenced_tiers: [Untouched]
        not_done: [Planned]
        set_status: Done
  waiver:
    dir: \"docs/waiver\"
    prefix: \"WAIVER\"
    required_fields: [\"Rule\", \"Scope\"]
    known_fields: [\"Expires\"]
    header_shape: \"yaml-frontmatter\"
";

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git should run");
    assert!(status.success(), "git {args:?} failed");
}

/// Milestones as `(number, Status, Realized-by)`; `fragments` are changesets.
fn repo(
    name: &str,
    milestones: &[(u32, &str, &str)],
    fragments: &[(&str, &str)],
) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-drift-{name}"));
    for d in ["docs/milestones", "src", ".changeset", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    for (n, status, locator) in milestones {
        let locator = if locator.is_empty() {
            String::new()
        } else {
            format!("Realized-by: {locator}\n")
        };
        std::fs::write(
            dir.join(format!("docs/milestones/MILE-{n}-x.md")),
            format!("---\nStatus: {status}\n{locator}---\n# {n} — X\n"),
        )
        .unwrap();
    }
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    for (file, text) in fragments {
        std::fs::write(dir.join(".changeset").join(file), text).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn check(dir: &Path) -> serde_json::Value {
    let out = common::urzua()
        .args(["check", "--rules", RULES])
        .current_dir(dir)
        .output()
        .expect("urzua should run");
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {stdout}"))
}

fn findings<'a>(report: &'a serde_json::Value, rule: &str) -> Vec<&'a serde_json::Value> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == rule)
        .collect()
}

#[test]
fn a_drifted_record_reports_its_status_fields_and_repair_separately() {
    let dir = repo("drifted", &[(1, "Planned", "code:src/a.rs")], &[]);
    let report = check(&dir);
    let found = findings(&report, "status.delivery-agreement");
    assert_eq!(found.len(), 1, "{report}");
    let detail = &found[0]["detail"];
    assert_eq!(detail["record"], "MILE-1", "{report}");
    assert_eq!(detail["stated_status"], "Planned", "{report}");
    assert_eq!(detail["computed_status"], "Done", "{report}");
    let repair = detail["repair_command"].as_str().unwrap_or_default();
    assert!(
        repair.starts_with("urzua fix --apply --ids ") && repair.contains("MILE-1-x.md"),
        "{report}"
    );
}

#[test]
fn a_claim_naming_an_open_record_reports_stated_and_claimed_status() {
    let dir = repo(
        "claim",
        &[(2, "Planned", "")],
        &[("c.md", "---\ncloses: [MILE-2]\n---\n\nA change.\n")],
    );
    let report = check(&dir);
    let found = findings(&report, "claim.status-agreement");
    assert_eq!(found.len(), 1, "{report}");
    let detail = &found[0]["detail"];
    assert_eq!(detail["record"], "MILE-2", "{report}");
    assert_eq!(detail["stated_status"], "Planned", "{report}");
    assert_eq!(detail["claimed_status"], "closed", "{report}");
}

#[test]
fn a_clean_corpus_reports_how_many_records_it_examined() {
    let dir = repo(
        "clean",
        &[(3, "Done", "code:src/a.rs"), (4, "Done", "code:src/a.rs")],
        &[],
    );
    let report = check(&dir);
    assert!(
        report["findings"].as_array().unwrap().is_empty(),
        "{report}"
    );
    let executed = report["rules_executed"]
        .as_array()
        .unwrap_or_else(|| panic!("no rules_executed: {report}"));
    let delivery = executed
        .iter()
        .find(|r| r["rule"] == "status.delivery-agreement")
        .unwrap_or_else(|| panic!("rule absent: {report}"));
    assert_eq!(delivery["population"]["examined"], 2, "{report}");
}

#[test]
fn a_drifted_record_makes_the_report_status_findings_present_and_a_clean_corpus_ok() {
    let drifted = check(&repo(
        "status-error",
        &[(5, "Planned", "code:src/a.rs")],
        &[],
    ));
    assert_eq!(drifted["status"], "findings-present", "{drifted}");
    let clean = check(&repo("status-ok", &[(6, "Done", "code:src/a.rs")], &[]));
    assert_eq!(clean["status"], "ok", "{clean}");
}

#[test]
fn a_waived_drifted_record_stays_in_the_report_marked_waived_and_does_not_fail_it() {
    let dir = repo("waived", &[(7, "Planned", "code:src/a.rs")], &[]);
    std::fs::create_dir_all(dir.join("docs/waiver")).unwrap();
    std::fs::write(
        dir.join("docs/waiver/WAIVER-1-x.md"),
        "---\nRule: status.delivery-agreement\nScope: docs/milestones/MILE-7-x.md\nExpires: 2999-01-01\n---\n# 1 — X\n",
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "waiver"]);
    let report = check(&dir);
    let found = findings(&report, "status.delivery-agreement");
    assert_eq!(found.len(), 1, "{report}");
    assert!(found[0]["waived"].is_string(), "{report}");
    assert_eq!(found[0]["detail"]["record"], "MILE-7", "{report}");
    assert_eq!(report["status"], "ok", "{report}");
}
