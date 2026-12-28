//! MILE-159: `revision_log.required` governs whether `fix --apply` needs a log section.
//! Real git-repo fixtures, real binary; all output is JSON.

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

fn commit_all(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "fixture"]);
}

fn run_urzua(dir: &Path, args: &[&str]) -> std::process::Output {
    common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run")
}

fn json(out: &std::process::Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"))
}

fn config(revision_log: &str) -> String {
    format!("schema_version: 2\nrules: {{embodiment.consistency: error}}\n\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: []\n{revision_log}")
}
const PATH: &str = "docs/adr/ADR-1-a.md";
const LOGLESS: &str =
    "---\nEmbodiment: Not started\nRealized-by: code:src/a.rs\n---\n# ADR-1: T\n\nBody.\n";

fn fixture(name: &str, revision_log: &str, record: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-fix-log-{name}"));
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(dir.join(".urzua/config.yaml"), config(revision_log)).unwrap();
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(dir.join(PATH), record).unwrap();
    commit_all(&dir);
    dir
}

#[test]
fn not_required_apply_writes_the_field_without_a_log_row() {
    let dir = fixture("optional", "    revision_log: {required: false}\n", LOGLESS);
    let out = run_urzua(&dir, &["fix", "--apply", "--force", "--by", "me"]);
    let v = json(&out);
    assert_eq!(v["status"], "applied", "{v}");
    let after = std::fs::read_to_string(dir.join(PATH)).unwrap();
    assert!(after.contains("Embodiment: Implemented"), "{after}");
    assert_eq!(
        after.replace("Embodiment: Implemented", "Embodiment: Not started"),
        LOGLESS
    );
}

#[test]
fn required_by_default_a_missing_section_fails_naming_the_record() {
    let dir = fixture("default", "", LOGLESS);
    let out = run_urzua(&dir, &["fix", "--apply", "--force", "--by", "me"]);
    let v = json(&out);
    assert_eq!(v["status"], "partial-failure", "{v}");
    assert_eq!(v["failed"][0]["record"], PATH, "{v}");
    assert!(
        v["failed"][0]["error"]
            .as_str()
            .unwrap()
            .contains("Revision log"),
        "{v}"
    );
    assert!(std::fs::read_to_string(dir.join(PATH))
        .unwrap()
        .contains("Not started"));
}

#[test]
fn required_true_declared_with_a_heading_fails_without_the_section() {
    let dir = fixture(
        "explicit",
        "    revision_log: {heading: History, required: true}\n",
        LOGLESS,
    );
    let v = json(&run_urzua(
        &dir,
        &["fix", "--apply", "--force", "--by", "me"],
    ));
    assert_eq!(v["status"], "partial-failure", "{v}");
    assert!(
        v["failed"][0]["error"]
            .as_str()
            .unwrap()
            .contains("History"),
        "{v}"
    );
}

#[test]
fn a_non_boolean_required_is_a_config_error() {
    let dir = fixture("bad", "    revision_log: {required: maybe}\n", LOGLESS);
    let out = run_urzua(&dir, &["fix"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
}

/// MILE-213 (ADR-94): `fix --apply` writes the type's `tool_class`, laid out by
/// the log's own header, so a repository whose vocabulary has no `structural`
/// never gets a row its own rule rejects.
#[test]
fn apply_writes_the_declared_tool_class_into_the_declared_columns() {
    let record = "---\nEmbodiment: Not started\nRealized-by: code:src/a.rs\n---\n# ADR-1: T\n\n> **Revision log**\n>\n> | Class | Date | Change |\n> |---|---|---|\n> | **major** | 2026-01-01 | Initial. |\n";
    let dir = fixture(
        "tool-class",
        "    revision_log:\n      marker: \"**Revision log**\"\n      classes: [major, minor]\n      class_column: Class\n      date_column: Date\n      tool_class: minor\n",
        record,
    );
    let out = run_urzua(&dir, &["fix", "--apply", "--force", "--by", "me"]);
    let v = json(&out);
    assert_eq!(v["status"], "applied", "{v}");
    let after = std::fs::read_to_string(dir.join(PATH)).unwrap();
    let row = after
        .lines()
        .find(|l| l.contains("Tool-authored"))
        .unwrap_or_else(|| panic!("no tool row in {after}"));
    assert!(row.starts_with("> | **minor** | "), "{row}");
    assert!(!after.contains("**structural**"), "{after}");
}

const LOG: &str =
    "\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n";

/// `BUG-325`: `required: false` allows a record without a log; it does not stop
/// a log that is there from taking its row, nor hide that none was written.
#[test]
fn not_required_a_log_that_exists_takes_its_row_and_a_missing_one_is_said() {
    let optional = "    revision_log: {required: false}\n";
    let with_log = format!("{LOGLESS}{LOG}");
    let dir = fixture("optional-log", optional, &with_log);
    let v = json(&run_urzua(
        &dir,
        &["fix", "--apply", "--force", "--by", "me"],
    ));
    assert_eq!(v["status"], "applied", "{v}");
    assert!(!v.to_string().contains("revision-log-absent"), "{v}");
    let after = std::fs::read_to_string(dir.join(PATH)).unwrap();
    let last = after.lines().last().unwrap();
    assert!(last.contains("Tool-authored (by me"), "{after}");
    assert_eq!(after.lines().count(), with_log.lines().count() + 1);

    let dir = fixture("optional-said", optional, LOGLESS);
    let v = json(&run_urzua(
        &dir,
        &["fix", "--apply", "--force", "--by", "me"],
    ));
    assert_eq!(v["status"], "applied", "{v}");
    let notice = v["notices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["subject"] == "revision-log-absent")
        .unwrap_or_else(|| panic!("no notice: {v}"));
    assert!(notice["message"].as_str().unwrap().contains(PATH), "{v}");
    assert_eq!(notice["detail"]["records"], serde_json::json!([PATH]));
}

#[test]
fn not_required_a_log_with_no_table_is_refused_not_passed_over() {
    let dir = fixture(
        "optional-broken",
        "    revision_log: {required: false}\n",
        &format!("{LOGLESS}\n> **Revision log**\n"),
    );
    let before = std::fs::read_to_string(dir.join(PATH)).unwrap();
    let v = json(&run_urzua(
        &dir,
        &["fix", "--apply", "--force", "--by", "me"],
    ));
    assert_eq!(v["status"], "partial-failure", "{v}");
    assert_eq!(std::fs::read_to_string(dir.join(PATH)).unwrap(), before);
}
