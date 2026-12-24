//! ADR-113 item 3, MILE-409: an `authority.gates` entry `{type, created, by}`
//! gates a record the pull request adds whose fields match, so a new waiver of
//! `status.delivery-agreement` on a bug fails `diff.decider-required` until a
//! decider authored or approved the head. An existing waiver whose head copy
//! matches is gated the same way when it is edited or renamed, whether or not
//! it matched before; deleting one, one that does not match, and a new waiver
//! of another rule or on another record, are not. Real git-repo fixtures and the real binary; all output is JSON.
//! Verifies: SPEC-3

mod common;

use common::git;
use std::path::Path;

const CONFIG: &str = "schema_version: 2
rules:
  diff.decider-required: error
record_types:
  bug:
    dir: docs/bugs
    prefix: BUG
    header_shape: yaml-frontmatter
    required_fields: [Status]
    statuses: {values: [Open, Fixed]}
  waiver:
    dir: docs/waiver
    prefix: WAIVER
    role: suppression
    header_shape: yaml-frontmatter
    required_fields: [Rule, Scope, Reason]
    known_fields: [Expires, Stable-Id]
authority:
  decider_table: base
  deciders:
    maintainers: {logins: [alice]}
  gates:
    - type: waiver
      created: {Rule: status.delivery-agreement, Scope: [\"docs/bugs/**\", \"*\"]}
      by: maintainers
";
const BUG: &str = "docs/bugs/BUG-1-a.md";
const OLD: &str = "docs/waiver/WAIVER-1-old.md";
const NEW: &str = "docs/waiver/WAIVER-2-new.md";
const OTHER: &str = "docs/waiver/WAIVER-4-other.md";

fn waiver(rule: &str, scope: &str, reason: &str) -> String {
    let sid: String = reason.chars().filter(char::is_ascii_alphanumeric).collect();
    format!("---\nStable-Id: {sid}\nRule: {rule}\nScope: {scope}\nReason: {reason}\nExpires: 2099-01-01\n---\n# WAIVER-1: T\n")
}

/// A repository whose HEAD holds the configuration, a Fixed bug and one waiver
/// of `status.delivery-agreement` on it and one of `field.quality`. The working
/// tree is the pull request.
fn fixture(name: &str) -> common::TempDir {
    fixture_with(name, CONFIG)
}

fn fixture_with(name: &str, config: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-creation-gate-{name}"));
    for d in ["docs/bugs", "docs/waiver", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    std::fs::write(dir.join(BUG), "---\nStatus: Fixed\n---\n# BUG-1: T\n").unwrap();
    std::fs::write(
        dir.join(OLD),
        waiver("status.delivery-agreement", BUG, "a case is to be written"),
    )
    .unwrap();
    std::fs::write(
        dir.join(OTHER),
        waiver("field.quality", BUG, "a style finding"),
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    dir
}

/// The working tree, staged, checked against `HEAD` as the pull request's base.
fn check(dir: &Path, author: &str) -> Vec<serde_json::Value> {
    run_check(dir, author).0
}

/// `check`, with the rule's `info` notices on the creation gate.
fn run_check(dir: &Path, author: &str) -> (Vec<serde_json::Value>, Vec<String>) {
    git(dir, &["add", "-A"]);
    let actors = dir.join("actors.json");
    std::fs::write(
        &actors,
        serde_json::json!({"schema": 1, "pr_author": author, "approvers": []}).to_string(),
    )
    .unwrap();
    let out = common::pushed(dir, |base| {
        common::urzua()
            .args(["check", "--base", base, "--actors"])
            .arg(&actors)
            .current_dir(dir)
            .output()
            .unwrap()
    });
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("json: {e}: {out:?}"));
    let exec = v["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == "diff.decider-required")
        .unwrap_or_else(|| panic!("the rule did not run: {v}"));
    assert_eq!(exec["status"], "ran", "{exec}");
    let notes = v["notices"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["subject"] == "diff.decider-required")
        .filter_map(|n| n["message"].as_str())
        .filter(|m| m.starts_with("creation gate"))
        .map(str::to_string)
        .collect();
    let findings = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "diff.decider-required")
        .cloned()
        .collect();
    (findings, notes)
}

#[test]
fn a_new_bug_waiver_of_delivery_agreement_needs_a_decider() {
    for scope in [BUG, "'*'"] {
        let dir = fixture("new");
        std::fs::write(
            dir.join(NEW),
            waiver("status.delivery-agreement", scope, "no case yet"),
        )
        .unwrap();
        let f = check(&dir, "mallory");
        assert_eq!(f.len(), 1, "{scope}: {f:?}");
        assert_eq!(f[0]["file"], NEW);
        let message = f[0]["message"].as_str().unwrap();
        assert!(
            message.contains("the record is new")
                && message
                    .contains("a waiver added or changed to match Rule status.delivery-agreement")
                && message.contains("maintainers"),
            "{message}"
        );
        assert!(
            check(&dir, "alice").is_empty(),
            "a decider's pull request passes"
        );
    }
}

#[test]
fn a_waiver_edited_or_renamed_into_the_gate_needs_a_decider() {
    let dir = fixture("edit-into");
    std::fs::write(
        dir.join(OTHER),
        waiver("status.delivery-agreement", BUG, "a style finding"),
    )
    .unwrap();
    let (f, notes) = run_check(&dir, "mallory");
    assert_eq!(f.len(), 1, "an edit in place: {f:?}");
    assert_eq!(
        notes,
        ["creation gate on type 'waiver' (the base revision's table): examined 1 new or changed record(s), 1 match a creation gate, 1 of them gated (0 new, 1 changed into a match, 0 changed while matching)"],
    );
    assert_eq!(f[0]["file"], OTHER);
    let message = f[0]["message"].as_str().unwrap();
    assert!(
        message.contains("did not match the gate at the merge base"),
        "{message}"
    );
    assert!(
        check(&dir, "alice").is_empty(),
        "a decider's pull request passes"
    );

    let dir = fixture("rename-into");
    let renamed = "docs/waiver/WAIVER-4-renamed.md";
    git(&dir, &["rm", "-q", OTHER]);
    std::fs::write(
        dir.join(renamed),
        waiver("status.delivery-agreement", BUG, "a style finding"),
    )
    .unwrap();
    let (f, notes) = run_check(&dir, "mallory");
    assert_eq!(f.len(), 1, "a rename and rewrite: {f:?}");
    assert_eq!(f[0]["file"], renamed);
    let message = f[0]["message"].as_str().unwrap();
    assert!(
        message.contains("did not match the gate at the merge base"),
        "a rename and rewrite: {message}"
    );
    assert_eq!(
        notes,
        ["creation gate on type 'waiver' (the base revision's table): examined 1 new or changed record(s), 1 match a creation gate, 1 of them gated (0 new, 1 changed into a match, 0 changed while matching)"],
        "a rename and rewrite"
    );
}

#[test]
fn a_waiver_edited_or_renamed_while_it_matches_needs_a_decider() {
    let base = waiver("status.delivery-agreement", BUG, "a case is to be written");
    for (what, head) in [
        (
            "an Expires extension",
            base.replace("Expires: 2099-01-01", "Expires: 2199-01-01"),
        ),
        (
            "a Reason edit",
            base.replace("Reason: a case is to be written", "Reason: reworded"),
        ),
        (
            "a body-only edit",
            format!("{base}\n| 2026-12-10 | a revision row | structural |\n"),
        ),
    ] {
        let dir = fixture("edit-matching");
        std::fs::write(dir.join(OLD), &head).unwrap();
        let (f, notes) = run_check(&dir, "mallory");
        assert_eq!(f.len(), 1, "{what}: {f:?}");
        assert_eq!(f[0]["file"], OLD);
        let message = f[0]["message"].as_str().unwrap();
        assert!(
            message.contains("matched the gate at the merge base and was changed"),
            "{what}: {message}"
        );
        assert_eq!(
            notes,
            ["creation gate on type 'waiver' (the base revision's table): examined 1 new or changed record(s), 1 match a creation gate, 1 of them gated (0 new, 0 changed into a match, 1 changed while matching)"],
            "{what}"
        );
        assert!(check(&dir, "alice").is_empty(), "{what}: a decider passes");
    }

    let dir = fixture("rename");
    git(&dir, &["mv", OLD, "docs/waiver/WAIVER-1-renamed.md"]);
    let (f, notes) = run_check(&dir, "mallory");
    assert_eq!(f.len(), 1, "a rename: {f:?}");
    assert_eq!(f[0]["file"], "docs/waiver/WAIVER-1-renamed.md");
    let message = f[0]["message"].as_str().unwrap();
    assert!(
        message.contains("matched the gate at the merge base and was changed"),
        "a rename: {message}"
    );
    assert_eq!(
        notes,
        ["creation gate on type 'waiver' (the base revision's table): examined 1 new or changed record(s), 1 match a creation gate, 1 of them gated (0 new, 0 changed into a match, 1 changed while matching)"],
        "a rename"
    );
}

#[test]
fn the_gate_is_read_from_the_table_decider_table_names() {
    let extend = |dir: &Path| {
        let base = std::fs::read_to_string(dir.join(OLD)).unwrap();
        std::fs::write(
            dir.join(OLD),
            base.replace("Expires: 2099-01-01", "Expires: 2199-01-01"),
        )
        .unwrap();
    };
    let gates = CONFIG.find("  gates:").unwrap();
    let head_table = CONFIG.replace("decider_table: base", "decider_table: head");

    let dir = fixture_with(
        "head-adds-gate",
        &head_table[..head_table.find("  gates:").unwrap()],
    );
    std::fs::write(dir.join(".urzua/config.yaml"), &head_table).unwrap();
    extend(&dir);
    let (f, notes) = run_check(&dir, "mallory");
    assert_eq!(
        f.len(),
        1,
        "a gate only the head declares, under the head's table: {f:?}"
    );
    assert_eq!(f[0]["file"], OLD);
    assert_eq!(
        notes,
        ["creation gate on type 'waiver': examined 1 new or changed record(s), 1 match a creation gate, 1 of them gated (0 new, 0 changed into a match, 1 changed while matching)"],
    );

    let dir = fixture("head-drops-gate");
    std::fs::write(dir.join(".urzua/config.yaml"), &CONFIG[..gates]).unwrap();
    extend(&dir);
    let (f, notes) = run_check(&dir, "mallory");
    assert_eq!(
        f.len(),
        1,
        "the head dropped the gate, the base table still gates: {f:?}"
    );
    assert_eq!(f[0]["file"], OLD);
    assert_eq!(
        notes,
        ["creation gate on type 'waiver' (the base revision's table): examined 1 new or changed record(s), 1 match a creation gate, 1 of them gated (0 new, 0 changed into a match, 1 changed while matching)"],
    );
}

#[test]
fn deleting_a_matching_waiver_is_not_gated() {
    let dir = fixture("delete");
    git(&dir, &["rm", "-q", OLD]);
    let (f, notes) = run_check(&dir, "mallory");
    assert!(f.is_empty(), "a deletion returns the finding: {f:?}");
    assert_eq!(
        notes,
        ["creation gate on type 'waiver' (the base revision's table): examined 0 new or changed record(s), 0 match a creation gate, 0 of them gated (0 new, 0 changed into a match, 0 changed while matching)"],
    );
}

#[test]
fn a_waiver_that_does_not_match_and_other_new_waivers_are_not_gated() {
    let dir = fixture("edit");
    std::fs::write(
        dir.join(OTHER),
        waiver("field.quality", BUG, "a style findng"),
    )
    .unwrap();
    assert!(
        check(&dir, "mallory").is_empty(),
        "an edit outside the gate"
    );

    let dir = fixture("other");
    std::fs::write(dir.join(NEW), waiver("field.quality", BUG, "other rule")).unwrap();
    std::fs::write(
        dir.join("docs/waiver/WAIVER-3-x.md"),
        waiver(
            "status.delivery-agreement",
            "docs/adr/ADR-1-x.md",
            "not a bug",
        ),
    )
    .unwrap();
    let (f, notes) = run_check(&dir, "mallory");
    assert!(f.is_empty(), "another rule or record: {f:?}");
    assert_eq!(
        notes,
        ["creation gate on type 'waiver' (the base revision's table): examined 2 new or changed record(s), 0 match a creation gate, 0 of them gated (0 new, 0 changed into a match, 0 changed while matching)"],
        "a run that gated nothing still says what it examined"
    );
}

#[test]
fn a_creation_gate_naming_an_undeclared_field_or_no_type_does_not_load() {
    let dir = fixture("load");
    for (from, to, what) in [
        ("Rule: status", "Rationale: status", "does not declare"),
        (
            "    - type: waiver\n      created",
            "    - created",
            "no `type`",
        ),
    ] {
        std::fs::write(dir.join(".urzua/config.yaml"), CONFIG.replacen(from, to, 1)).unwrap();
        let out = common::urzua()
            .args(["check"])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{what}: {out:?}");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            text.contains("authority.gates[0]") && text.contains(what),
            "{text}"
        );
    }
}
