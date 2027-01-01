//! A newcomer's first waiver (`MILE-442`): a repository with no waiver type is
//! told the command that adds one, the command adds it to the configuration that
//! exists, and the waiver it then drafts is honoured once a person fills it in.
//!
//! Verifies: SPEC-5, SPEC-10, SPEC-25

mod common;

use serde_json::{json, Value};
use std::path::Path;

fn repo(label: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-first-waiver-{label}"));
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.email", "test@example.com"]);
    common::git(&dir, &["config", "user.name", "test"]);
    common::git(&dir, &["commit", "-q", "--allow-empty", "-m", "start"]);
    dir
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    assert!(out.stderr.is_empty(), "{args:?} wrote on stderr");
    let report: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{args:?}: not JSON: {e}"));
    common::assert_next_action_agrees(&report);
    (out.status.code(), report)
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn config(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(".urzua/config.yaml")).unwrap()
}

const BROKEN: &str = "---\nStatus: Accepted\n---\n# 9 — A title whose number is wrong\n";

const HAND_WRITTEN: &str = "# Ours, with comments.
schema_version: 2
fail_on: warning   # the whole backlog is waived

record_types:
    # Decisions.
    adr:
        dir: docs/adr
        prefix: ADR
        header_shape: yaml-frontmatter
        required_fields: [Status]   # nothing else yet

# What is held.
rules:
    header.required-fields: error
    filename.title-consistency: warn # since the rename

authority: {decider_table: base}
";

fn adopted(label: &str, config: &str) -> common::TempDir {
    let dir = repo(label);
    write(dir.path(), "docs/adr/ADR-1-x.md", BROKEN);
    write(dir.path(), ".urzua/config.yaml", config);
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "adopt"]);
    dir
}

/// Drafts, fills in and applies the one waiver, from the refusal on.
fn waive_the_backlog(dir: &common::TempDir) -> Value {
    let at = dir.path();
    let (code, refused) = run(at, &["waive", "--from-report"]);
    assert_eq!(code, Some(2), "{refused}");
    assert_eq!(
        refused["next_action_argv"],
        json!(["urzua", "init", "--types", "waiver"]),
        "{refused}"
    );
    let argv: Vec<String> = serde_json::from_value(refused["next_action_argv"].clone()).unwrap();
    let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    let (code, added) = run(at, &args);
    assert_eq!(code, Some(0), "{added}");
    assert_eq!(added["written"], true, "{added}");
    common::git(dir, &["add", "-A"]);

    let (code, drafted) = run(at, &["waive", "--from-report", "--apply"]);
    assert_eq!(code, Some(0), "{drafted}");
    assert_eq!(drafted["drafts"].as_array().unwrap().len(), 1, "{drafted}");
    let draft = drafted["drafts"][0]["path"].as_str().unwrap();
    common::git(dir, &["add", "-A"]);
    let (_, pending) = run(at, &["check"]);
    assert!(
        waived(&pending).is_empty(),
        "a draft hides nothing: {pending}"
    );

    let text = std::fs::read_to_string(at.join(draft)).unwrap();
    let filled = text.replace(
        "Reason: Pending\n",
        "Reason: The title is quoted elsewhere\nExpires: 2999-01-01\n",
    );
    assert_ne!(text, filled, "{text}");
    std::fs::write(at.join(draft), filled).unwrap();
    let (code, honoured) = run(at, &["check"]);
    assert_eq!(code, Some(0), "{honoured}");
    assert_eq!(waived(&honoured), ["filename.title-consistency"]);
    honoured
}

fn waived(report: &Value) -> Vec<&str> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| !f["waived"].is_null())
        .filter_map(|f| f["rule"].as_str())
        .collect()
}

#[test]
fn a_hand_written_configuration_gains_the_type_and_honours_the_filled_in_waiver() {
    let dir = adopted("hand-written", HAND_WRITTEN);
    let honoured = waive_the_backlog(&dir);
    let open: Vec<&Value> = honoured["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["waived"].is_null())
        .collect();
    assert!(open.is_empty(), "the waiver itself is clean: {open:?}");

    // Every line that was there is still there, in order.
    let after = config(dir.path());
    let mut lines = after.lines();
    for line in HAND_WRITTEN.lines() {
        assert!(lines.any(|l| l == line), "lost {line:?} in\n{after}");
    }
    let parsed: Value = yaml_serde::from_str(&after).unwrap();
    assert_eq!(parsed["record_types"]["waiver"]["role"], "suppression");
    assert_eq!(parsed["rules"]["waiver.matches-nothing"], "warn");
    assert!(
        parsed["rules"]["field.quality"].is_null(),
        "a rule that would also judge a type already there is the person's to add: {after}"
    );
    assert!(dir.path().join(".urzua/templates/waiver.md").is_file());
}

#[test]
fn a_repository_init_adopted_gains_the_type_and_honours_the_filled_in_waiver() {
    let dir = repo("adopt");
    write(dir.path(), "docs/adr/ADR-1-x.md", BROKEN);
    common::git(&dir, &["add", "-A"]);
    let (code, report) = run(dir.path(), &["init"]);
    assert_eq!(code, Some(0), "{report}");
    let path = dir.path().join(".urzua/config.yaml");
    let level = "filename.title-consistency: ";
    let raised = config(dir.path()).replace(&format!("{level}warn"), &format!("{level}error"));
    assert!(raised.contains(&format!("{level}error")));
    std::fs::write(&path, raised).unwrap();
    common::git(&dir, &["add", "-A"]);
    waive_the_backlog(&dir);
}

#[test]
fn the_waiver_profile_is_written_with_the_others_and_drafts() {
    let dir = repo("profile");
    let (code, report) = run(dir.path(), &["init", "--types", "adr,waiver"]);
    assert_eq!(code, Some(0), "{report}");
    assert!(no_waiver_notice(&report).is_none(), "{report}");
    write(dir.path(), "docs/adr/ADR-1-x.md", BROKEN);
    common::git(&dir, &["add", "-A"]);
    let (code, drafted) = run(dir.path(), &["waive", "--from-report"]);
    assert_eq!(code, Some(0), "{drafted}");
    assert!(!drafted["drafts"].as_array().unwrap().is_empty());
}

fn no_waiver_notice(report: &Value) -> Option<Value> {
    report["notices"]
        .as_array()?
        .iter()
        .find(|n| n["subject"] == "no-waiver-type")
        .cloned()
}

#[test]
fn init_says_it_wrote_no_waiver_type_and_names_the_command() {
    let fresh = repo("notice-fresh");
    let (_, report) = run(fresh.path(), &["init", "--types", "adr"]);
    let adopt = repo("notice-adopt");
    write(adopt.path(), "docs/adr/ADR-1-x.md", BROKEN);
    common::git(&adopt, &["add", "-A"]);
    let (_, adopted) = run(adopt.path(), &["init"]);
    for report in [report, adopted] {
        let notice = no_waiver_notice(&report).unwrap_or_else(|| panic!("no notice: {report}"));
        assert_eq!(notice["severity"], "info");
        assert_eq!(notice["detail"]["command"], "urzua init --types waiver");
    }
}

#[test]
fn a_dry_run_shows_the_file_the_real_run_writes_and_writes_nothing() {
    let dir = adopted("dry", HAND_WRITTEN);
    let (code, dry) = run(dir.path(), &["init", "--types", "waiver", "--dry-run"]);
    assert_eq!(code, Some(0), "{dry}");
    assert_eq!(config(dir.path()), HAND_WRITTEN);
    run(dir.path(), &["init", "--types", "waiver"]);
    assert_eq!(dry["config_yaml"].as_str().unwrap(), config(dir.path()));
}

/// What cannot be added is refused with the configuration untouched, and the
/// refusal carries the entry to paste.
#[test]
fn a_type_that_cannot_be_added_is_refused_and_nothing_is_written() {
    let flow = "schema_version: 2\nrecord_types: {adr: {dir: docs/adr, header_shape: yaml-frontmatter}}\nrules: {header.case-variant-key: warn}\n";
    let gated = format!(
        "{}\n",
        HAND_WRITTEN.trim_end().replace(
            "authority: {decider_table: base}",
            "authority: {decider_table: base, waivable: never, deciders: {leads: {logins: [ana]}}, gates: [{paths: [.urzua/config.yaml], by: leads}]}"
        )
    );
    let role = HAND_WRITTEN.replace(
        "\n# What is held.",
        "    exemption:\n        dir: docs/exemption\n        role: suppression\n\n# What is held.",
    );
    for (label, text, types, needle) in [
        ("flow", flow, "waiver", "effective_requires"),
        ("gated", gated.as_str(), "waiver", "effective_requires"),
        ("role", role.as_str(), "waiver", "exemption"),
        ("declared", HAND_WRITTEN, "adr", "already"),
        ("pairs", HAND_WRITTEN, "rfc", "relation_pairs"),
    ] {
        let dir = adopted(label, text);
        let (code, report) = run(dir.path(), &["init", "--types", types]);
        assert_eq!(code, Some(2), "{label}: {report}");
        let error = report["error"].as_str().unwrap();
        assert!(error.contains(needle), "{label}: {error}");
        assert_eq!(config(dir.path()), text, "{label}");
        assert!(!dir.path().join(".urzua/templates").exists(), "{label}");
        assert!(!dir.path().join("docs/waiver").exists(), "{label}");
    }
}
