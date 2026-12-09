//! MILE-405 (`ADR-111` item 3): a configuration declares an evidence category
//! beyond the built-in ones as a tier's `evidence` under `embodiment.tiers`,
//! every record type may cite it in `Realized-by`, pinned like any locator, and
//! a prefix no category names is a finding. Real git fixtures, real binary.
//! Verifies: SPEC-3

mod common;

use common::{commit_all, git};
use std::path::Path;

const TIERS: &str = "embodiment:\n  drift: Drift detected\n  tiers:\n    - {state: Evaluated, evidence: result, claims_built: true}\n    - {state: Verified, evidence: test, claims_built: true}\n    - {state: Implemented, evidence: code, claims_built: true}\n  none: Not started\n";
const TYPES: &str = "record_types:\n  adr:\n    dir: docs/adr\n    prefix: ADR\n    header_shape: yaml-frontmatter\n    required_fields: [Status]\n    known_fields: [Embodiment, Realized-by]\n  bug:\n    dir: docs/bugs\n    prefix: BUG\n    header_shape: yaml-frontmatter\n    required_fields: [Status]\n    known_fields: [Realized-by]\nrules:\n  embodiment.consistency: error\n  embodiment.locator-exists: error\n";
const ADR: &str = "docs/adr/ADR-1-x.md";
const BUG: &str = "docs/bugs/BUG-1-x.md";
const RESULT: &str = "results/run.json";
const V1: &str = "{\"pass\": 41, \"fail\": 0}\n";
const V2: &str = "{\"pass\": 40, \"fail\": 1}\n";

fn sha256(content: &str) -> String {
    use std::io::Write;
    let mut child = std::process::Command::new("sha256sum")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(content.as_bytes())
        .unwrap();
    String::from_utf8(child.wait_with_output().unwrap().stdout)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
}

/// An ADR stating the declared tier and a bug, each pinning the result file at
/// the hash of `V1` under `bug_prefix`.
fn fixture(name: &str, tiers: &str, bug_prefix: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-declared-evidence-{name}"));
    for d in ["docs/adr", "docs/bugs", "results", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!("schema_version: 2\n{tiers}{TYPES}"),
    )
    .unwrap();
    std::fs::write(dir.join(RESULT), V1).unwrap();
    let pin = format!("{RESULT}@sha256:{}", sha256(V1));
    std::fs::write(
        dir.join(ADR),
        format!("---\nStatus: Accepted\nEmbodiment: Evaluated\nRealized-by: result:{pin}\n---\n# 1: T\n"),
    )
    .unwrap();
    std::fs::write(
        dir.join(BUG),
        format!("---\nStatus: Fixed\nRealized-by: {bug_prefix}:{pin}\n---\n# 1: T\n"),
    )
    .unwrap();
    commit_all(&dir, 0);
    dir
}

fn run(dir: &Path, args: &[&str]) -> serde_json::Value {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("json: {e}: {out:?}"))
}

fn findings<'a>(report: &'a serde_json::Value, rule: &str) -> Vec<&'a serde_json::Value> {
    report["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("no findings: {report}"))
        .iter()
        .filter(|f| f["rule"] == rule)
        .collect()
}

#[test]
fn a_declared_category_is_evidence_at_its_tier_for_every_record_type() {
    let dir = fixture("declared", TIERS, "result");
    let report = run(&dir, &["check"]);
    assert!(
        findings(&report, "embodiment.locator-exists").is_empty(),
        "{report}"
    );
    assert!(
        findings(&report, "embodiment.consistency").is_empty(),
        "the stated Evaluated agrees with the computed tier: {report}"
    );
    assert!(
        findings(&report, "embodiment.pin-stale").is_empty(),
        "{report}"
    );
    for record in [ADR, BUG] {
        let explained = run(&dir, &["explain", record]);
        let cited: Vec<(&str, &str)> = explained["evidenced_by"]
            .as_array()
            .unwrap_or_else(|| panic!("{explained}"))
            .iter()
            .map(|e| (e["path"].as_str().unwrap(), e["tier"].as_str().unwrap()))
            .collect();
        assert_eq!(cited, [(RESULT, "result")], "{record}: {explained}");
    }
}

#[test]
fn editing_a_pinned_result_file_is_drift() {
    let dir = fixture("drift", TIERS, "result");
    std::fs::write(dir.join(RESULT), V2).unwrap();
    commit_all(&dir, 0);
    let report = run(&dir, &["check"]);
    let stale = findings(&report, "embodiment.pin-stale");
    let files: Vec<&str> = stale.iter().map(|f| f["file"].as_str().unwrap()).collect();
    assert_eq!(files, [ADR, BUG], "{report}");
    assert!(
        stale[0]["message"].as_str().unwrap().contains(RESULT),
        "{report}"
    );
    let consistency = findings(&report, "embodiment.consistency");
    assert_eq!(consistency.len(), 1, "{report}");
    assert!(
        consistency[0]["message"]
            .as_str()
            .unwrap()
            .contains("'Drift detected'"),
        "{report}"
    );
}

#[test]
fn a_prefix_no_category_names_is_a_finding_naming_the_prefix_and_the_record() {
    let dir = fixture("unknown", TIERS, "reslt");
    let report = run(&dir, &["check"]);
    let found = findings(&report, "embodiment.locator-exists");
    assert_eq!(found.len(), 1, "{report}");
    assert_eq!(found[0]["file"], BUG, "{report}");
    let message = found[0]["message"].as_str().unwrap();
    assert!(
        message.contains("'reslt'") && message.contains("result"),
        "{message}"
    );
}

#[test]
fn without_the_declaration_the_same_prefix_is_a_finding() {
    let base = "embodiment:\n  drift: Drift detected\n  tiers:\n    - {state: Verified, evidence: test, claims_built: true}\n    - {state: Implemented, evidence: code, claims_built: true}\n  none: Not started\n";
    let dir = fixture("undeclared", base, "result");
    let report = run(&dir, &["check"]);
    let files: Vec<&str> = findings(&report, "embodiment.locator-exists")
        .iter()
        .map(|f| f["file"].as_str().unwrap())
        .collect();
    assert_eq!(files, [ADR, BUG], "{report}");
}

#[test]
fn fix_pin_gives_a_declared_category_locator_its_first_pin() {
    let dir = fixture("first-pin", TIERS, "result");
    std::fs::write(
        dir.join(BUG),
        format!("---\nStatus: Fixed\nRealized-by: result:{RESULT}\n---\n# 1: T\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n"),
    )
    .unwrap();
    commit_all(&dir, 0);
    let listed = run(&dir, &["fix", "--pin", "--ids", BUG]);
    assert_eq!(listed["status"], "pins-available", "{listed}");
    let out = run(
        &dir,
        &[
            "fix",
            "--pin",
            "--apply",
            "--ids",
            BUG,
            "--by",
            "ana",
            "--actor",
            "agent",
            "--reason",
            "run.json is the result this fix rests on.",
        ],
    );
    assert_eq!(out["status"], "applied", "{out}");
    let text = std::fs::read_to_string(dir.join(BUG)).unwrap();
    assert!(
        text.contains(&format!("result:{RESULT}@sha256:{}", sha256(V1))),
        "{text}"
    );
}

#[test]
fn a_locator_of_an_unknown_category_governs_nothing_and_never_drifts() {
    let dir = fixture("unknown-no-evidence", TIERS, "tests");
    let explained = run(&dir, &["explain", RESULT]);
    let governing: Vec<&str> = explained["governing_records"]
        .as_array()
        .unwrap_or_else(|| panic!("{explained}"))
        .iter()
        .map(|g| g["record"].as_str().unwrap())
        .collect();
    assert_eq!(
        governing,
        [ADR],
        "only the declared result: locator governs: {explained}"
    );
    std::fs::write(dir.join(RESULT), V2).unwrap();
    commit_all(&dir, 0);
    let report = run(&dir, &["check"]);
    let stale: Vec<&str> = findings(&report, "embodiment.pin-stale")
        .iter()
        .map(|f| f["file"].as_str().unwrap())
        .collect();
    assert_eq!(stale, [ADR], "{report}");
    let unknown = findings(&report, "embodiment.locator-exists");
    assert_eq!(unknown.len(), 1, "{report}");
    assert_eq!(unknown[0]["file"], BUG, "{report}");
}
