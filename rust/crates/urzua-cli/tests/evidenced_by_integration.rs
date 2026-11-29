//! MILE-378: each record lists the tests that cite it (`evidenced_by`, in
//! `explain` and `export`), and `evidence.accepted-uncited` reports an accepted
//! record nothing cites. Real git-repo fixtures, real binary.
//! Verifies: SPEC-2

mod common;

use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git should run");
    assert!(status.success(), "git {args:?} failed");
}

const BASE: &str = "schema_version: 2\nembodiment:\n  drift: Drift detected\n  tiers:\n    - {state: Verified, evidence: test, claims_built: true}\n    - {state: Implemented, evidence: code, claims_built: true}\n    - {state: Specified, evidence: spec}\n  none: Not started\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: []\n    known_fields: [\"Status\", \"Realized-by\"]\n    statuses:\n      values: [Proposed, Accepted]\n      success: [Accepted]\nrules:\n  embodiment.back-pointer-resolution:\n    level: error\n    back_pointer_paths: [src]\n    test_paths: [src/tests]\n";

/// ADR-1 is cited only through `Realized-by`, ADR-2 only through a `Verifies:`
/// comment, ADR-3 through both, ADR-4 by nothing; ADR-5 is not accepted.
fn fixture(name: &str, rules: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-evidenced-{name}"));
    for d in ["docs/adr", "src/tests", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join(".urzua/config.yaml"), format!("{BASE}{rules}")).unwrap();
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(
        dir.join("src/tests/t.rs"),
        "// Verifies: ADR-2\nfn t() {}\n\n// Verifies: ADR-3\nfn u() {}\n",
    )
    .unwrap();
    let records = [
        ("ADR-1-a.md", "Accepted", "test:src/tests/t.rs#L2"),
        ("ADR-2-b.md", "Accepted", ""),
        ("ADR-3-c.md", "Accepted", "code:src/a.rs"),
        ("ADR-4-d.md", "Accepted", ""),
        ("ADR-5-e.md", "Proposed", ""),
    ];
    for (file, status, realized_by) in records {
        let realized = if realized_by.is_empty() {
            String::new()
        } else {
            format!("Realized-by: {realized_by}\n")
        };
        std::fs::write(
            dir.join("docs/adr").join(file),
            format!("---\nStatus: {status}\n{realized}---\n# T\n"),
        )
        .unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn run(dir: &Path, args: &[&str]) -> serde_json::Value {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"))
}

fn evidenced(v: &serde_json::Value) -> Vec<(String, Option<u64>, String, String)> {
    v["evidenced_by"]
        .as_array()
        .unwrap_or_else(|| panic!("no evidenced_by: {v}"))
        .iter()
        .map(|e| {
            (
                e["path"].as_str().unwrap().to_string(),
                e["line"].as_u64(),
                e["tier"].as_str().unwrap().to_string(),
                e["source"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn entry(
    path: &str,
    line: Option<u64>,
    tier: &str,
    source: &str,
) -> (String, Option<u64>, String, String) {
    (path.into(), line, tier.into(), source.into())
}

#[test]
fn explain_lists_a_record_cited_only_through_realized_by() {
    let dir = fixture("realized", "");
    let v = run(&dir, &["explain", "docs/adr/ADR-1-a.md"]);
    assert_eq!(
        evidenced(&v),
        [entry("src/tests/t.rs", Some(2), "test", "realized-by")],
        "{v}"
    );
}

#[test]
fn explain_lists_a_record_cited_only_through_a_verifies_comment() {
    let dir = fixture("verifies", "");
    let v = run(&dir, &["explain", "docs/adr/ADR-2-b.md"]);
    assert_eq!(
        evidenced(&v),
        [entry("src/tests/t.rs", Some(1), "test", "back-pointer")],
        "{v}"
    );
}

#[test]
fn explain_lists_both_sources_and_accepts_a_record_id() {
    let dir = fixture("both", "");
    let v = run(&dir, &["explain", "ADR-3"]);
    assert_eq!(v["path"], "docs/adr/ADR-3-c.md", "{v}");
    assert_eq!(
        evidenced(&v),
        [
            entry("src/a.rs", None, "code", "realized-by"),
            entry("src/tests/t.rs", Some(4), "test", "back-pointer"),
        ],
        "{v}"
    );
}

#[test]
fn explain_lists_nothing_for_an_uncited_record_and_no_key_for_a_source_file() {
    let dir = fixture("neither", "");
    let v = run(&dir, &["explain", "docs/adr/ADR-4-d.md"]);
    assert_eq!(v["evidenced_by"], serde_json::json!([]), "{v}");
    let file = run(&dir, &["explain", "src/a.rs"]);
    assert!(file.get("evidenced_by").is_none(), "{file}");
}

const RULE: &str =
    "  evidence.accepted-uncited:\n    level: error\n    types: [adr]\n    tiers: [test]\n";

fn execution(v: &serde_json::Value) -> &serde_json::Value {
    v["rules_executed"]
        .as_array()
        .and_then(|r| r.iter().find(|e| e["rule"] == "evidence.accepted-uncited"))
        .unwrap_or_else(|| panic!("no execution: {v}"))
}

fn uncited(v: &serde_json::Value) -> Vec<String> {
    let mut files: Vec<String> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "evidence.accepted-uncited")
        .map(|f| f["file"].as_str().unwrap().to_string())
        .collect();
    files.sort();
    files
}

#[test]
fn the_rule_reports_an_accepted_record_no_test_cites() {
    let dir = fixture("rule", RULE);
    let v = run(&dir, &["check"]);
    // ADR-3's code locator is not a listed tier, but its `Verifies:` comment is;
    // ADR-2 is cited only by a comment and is not reported.
    assert_eq!(uncited(&v), ["docs/adr/ADR-4-d.md"], "{v}");
    let population = &execution(&v)["population"];
    assert_eq!(population["eligible"], 4, "{population}");
    assert_eq!(population["examined"], 4, "{population}");
}

#[test]
fn the_rule_counts_a_code_locator_only_when_code_is_a_listed_tier() {
    let dir = fixture("code-tier", &RULE.replace("[test]", "[code]"));
    let v = run(&dir, &["check"]);
    assert_eq!(
        uncited(&v),
        [
            "docs/adr/ADR-1-a.md",
            "docs/adr/ADR-2-b.md",
            "docs/adr/ADR-4-d.md"
        ],
        "{v}"
    );
}

#[test]
fn a_declaration_matching_no_record_reports_eligible_zero() {
    let dir = fixture("none", &format!("{RULE}    statuses: [Retired]\n"));
    let v = run(&dir, &["check"]);
    assert!(uncited(&v).is_empty(), "{v}");
    let population = &execution(&v)["population"];
    assert_eq!(population["eligible"], 0, "{population}");
    assert_eq!(population["examined"], 0, "{population}");
}

#[test]
fn the_rule_is_off_unless_declared() {
    let dir = fixture("off", "");
    let v = run(&dir, &["check"]);
    assert!(uncited(&v).is_empty(), "{v}");
}

#[test]
fn export_carries_evidenced_by_per_record() {
    let dir = fixture("export", "");
    let v = run(&dir, &["export", "--format", "json"]);
    let of = |id: &str| -> serde_json::Value {
        v["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap_or_else(|| panic!("no {id}: {v}"))
            .clone()
    };
    assert_eq!(
        evidenced(&of("ADR-2")),
        [entry("src/tests/t.rs", Some(1), "test", "back-pointer")]
    );
    assert_eq!(of("ADR-4")["evidenced_by"], serde_json::json!([]));
}

#[cfg(unix)]
#[test]
fn explain_falls_back_to_realized_by_when_a_verifies_source_is_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fixture("unreadable", "");
    let file = dir.join("src/tests/t.rs");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&file).is_ok() {
        return;
    }
    let v = run(&dir, &["explain", "docs/adr/ADR-1-a.md"]);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(v["status"], "ok", "{v}");
    assert_eq!(
        evidenced(&v),
        [entry("src/tests/t.rs", Some(2), "test", "realized-by")],
        "{v}"
    );
    assert!(
        v["notices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["subject"] == "explain.evidenced-by"),
        "{v}"
    );
}
