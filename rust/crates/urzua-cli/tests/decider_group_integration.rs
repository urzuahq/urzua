//! MILE-391 (`ADR-109`): `status.decider-group-needed` names the decider group a
//! gated status move needs, with the logins a committed `authority` table
//! resolves for it: the base revision's under `--base`, the commit `--at` names
//! under `--stdin-path`, and HEAD's under `--stdin-path` with no `--at`. Never
//! the change's own table. Real git-repo fixtures and the real binary.

mod common;

use std::path::Path;
use std::process::{Command, Output};

const RULE: &str = "status.decider-group-needed";
const PATH_1: &str = "docs/adr/ADR-1-a.md";
const CONFIG: &str = ".urzua/config.yaml";
const PROPOSED: &str = "---\nStatus: Proposed\n---\n# ADR-1: T\n\nprose\n";
const ACCEPTED: &str = "---\nStatus: Accepted\n---\n# ADR-1: T\n\nprose\n";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git should run");
    assert!(out.status.success(), "git {args:?} failed: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn config(logins: &str) -> String {
    config_with(
        "adr",
        logins,
        "    - {type: adr, to: [Accepted, Rejected], by: maintainers}\n",
    )
}

fn config_with(type_key: &str, logins: &str, gates: &str) -> String {
    format!(
        "schema_version: 2\nrules: {{header.required-fields: error}}\nrecord_types:\n  {type_key}:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    statuses:\n      values: [Proposed, Accepted, Rejected]\nauthority:\n  deciders:\n    maintainers: {{logins: [{logins}]}}\n    editors: {{logins: [eve]}}\n  gates:\n{gates}"
    )
}

/// A repository whose HEAD commits a `Proposed` ADR-1 and a configuration
/// whose group lists `logins`. Returns the directory and the commit id.
fn fixture(name: &str, logins: &str) -> (common::TempDir, String) {
    let dir = common::TempDir::new(&format!("urzua-decider-group-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join(PATH_1), PROPOSED).unwrap();
    std::fs::write(dir.join(CONFIG), config(logins)).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    let sha = git(&dir, &["rev-parse", "HEAD"]);
    (dir, sha)
}

fn run(dir: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    use std::io::Write;
    let mut child = common::urzua()
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.unwrap_or("").as_bytes());
    child.wait_with_output().unwrap()
}

fn findings(out: &Output) -> Vec<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"));
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == RULE)
        .cloned()
        .collect()
}

/// The one finding, compared whole: a dropped or renamed key fails.
fn assert_needs(out: &Output, logins: &[&str], rev: &str) {
    let f = findings(out);
    assert_eq!(f.len(), 1, "{out:?}");
    assert_eq!(f[0]["severity"], "info", "{}", f[0]);
    assert_eq!(f[0]["file"], PATH_1, "{}", f[0]);
    assert_eq!(
        f[0]["detail"],
        serde_json::json!({
            "record": "ADR-1",
            "field": "Status",
            "from": "Proposed",
            "to": "Accepted",
            "gate": "type adr to Accepted, Rejected",
            "group": "maintainers",
            "logins": logins,
            "authority_rev": rev,
        }),
    );
}

#[test]
fn base_run_reads_the_logins_from_the_base_revision() {
    let (dir, base) = fixture("base", "Alice, bob");
    std::fs::write(dir.join(CONFIG), config("mallory")).unwrap();
    std::fs::write(dir.join(PATH_1), ACCEPTED).unwrap();
    let out = run(&dir, &["check", "--base", "HEAD"], None);
    assert_needs(&out, &["Alice", "bob"], &base);
    assert_eq!(out.status.code(), Some(0), "info never blocks: {out:?}");
}

#[test]
fn stdin_at_reads_the_logins_from_the_named_commit() {
    let (dir, first) = fixture("stdin-at", "Alice");
    std::fs::write(dir.join(CONFIG), config("carol")).unwrap();
    git(&dir, &["commit", "-q", "-am", "tip"]);
    std::fs::write(dir.join(CONFIG), config("mallory")).unwrap();
    let out = run(
        &dir,
        &["check", "--stdin-path", PATH_1, "--at", &first],
        Some(ACCEPTED),
    );
    assert_needs(&out, &["Alice"], &first);
}

#[test]
fn stdin_without_at_reads_the_logins_from_head_not_the_work_tree() {
    let (dir, head) = fixture("stdin-head", "Alice");
    std::fs::write(dir.join(CONFIG), config("mallory")).unwrap();
    let out = run(&dir, &["check", "--stdin-path", PATH_1], Some(ACCEPTED));
    assert_needs(&out, &["Alice"], &head);
}

#[test]
fn no_move_and_a_new_record() {
    let (dir, _) = fixture("no-move", "Alice");
    let same = run(&dir, &["check", "--stdin-path", PATH_1], Some(PROPOSED));
    assert!(findings(&same).is_empty(), "{same:?}");
    let new = run(
        &dir,
        &["check", "--stdin-path", "docs/adr/ADR-2-b.md"],
        Some("---\nStatus: Accepted\n---\n# ADR-2: T\n\nprose\n"),
    );
    let f = findings(&new);
    assert_eq!(f.len(), 1, "{new:?}");
    assert!(f[0]["detail"].get("from").is_none(), "{}", f[0]);
    assert_eq!(f[0]["detail"]["to"], "Accepted");
}

#[test]
fn a_sweep_is_not_applicable() {
    let (dir, _) = fixture("sweep", "Alice");
    let out = run(&dir, &["check"], None);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let entry = v["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["rule"] == RULE)
        .cloned();
    assert_eq!(entry.unwrap()["status"], "not-applicable", "{v}");
}

#[test]
fn a_change_that_renames_the_type_and_rewrites_the_gates_is_still_judged_by_the_committed_ones() {
    let (dir, base) = fixture("rename-type", "Alice");
    std::fs::write(
        dir.join(CONFIG),
        config_with(
            "decision",
            "Alice",
            "    - {type: decision, to: [Rejected], by: maintainers}\n",
        ),
    )
    .unwrap();
    std::fs::write(dir.join(PATH_1), ACCEPTED).unwrap();
    let out = run(&dir, &["check", "--base", "HEAD"], None);
    let f = findings(&out);
    assert_eq!(f.len(), 1, "{out:?}");
    assert_eq!(f[0]["detail"]["group"], "maintainers", "{}", f[0]);
    assert_eq!(f[0]["detail"]["authority_rev"], base, "{}", f[0]);
}

#[test]
fn two_gates_on_one_move_give_two_findings() {
    let dir = common::TempDir::new("urzua-decider-group-two");
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join(PATH_1), PROPOSED).unwrap();
    std::fs::write(
        dir.join(CONFIG),
        config_with(
            "adr",
            "Alice",
            "    - {type: adr, to: [Accepted], by: maintainers}\n    - {type: adr, to: [Accepted], by: editors}\n",
        ),
    )
    .unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    std::fs::write(dir.join(PATH_1), ACCEPTED).unwrap();
    let out = run(&dir, &["check", "--base", "HEAD"], None);
    let mut groups: Vec<String> = findings(&out)
        .iter()
        .map(|f| f["detail"]["group"].as_str().unwrap().to_string())
        .collect();
    groups.sort();
    assert_eq!(groups, ["editors", "maintainers"], "{out:?}");
}

#[test]
fn a_lowercase_status_matches_the_gate() {
    let (dir, _) = fixture("lowercase", "Alice");
    let out = run(
        &dir,
        &["check", "--stdin-path", PATH_1],
        Some("---\nStatus: accepted\n---\n# ADR-1: T\n\nprose\n"),
    );
    let f = findings(&out);
    assert_eq!(f.len(), 1, "{out:?}");
    assert_eq!(f[0]["detail"]["to"], "accepted");
}

#[test]
fn a_renamed_record_without_a_stable_id_is_read_as_new_and_still_reported() {
    let (dir, _) = fixture("rename", "Alice");
    git(&dir, &["mv", PATH_1, "docs/adr/ADR-1-renamed.md"]);
    std::fs::write(dir.join("docs/adr/ADR-1-renamed.md"), ACCEPTED).unwrap();
    git(&dir, &["add", "-A"]);
    let out = run(&dir, &["check", "--base", "HEAD"], None);
    let f = findings(&out);
    assert_eq!(f.len(), 1, "{out:?}");
    assert!(f[0]["detail"].get("from").is_none(), "{}", f[0]);
}

#[test]
fn an_unreadable_committed_copy_gives_no_from() {
    let dir = common::TempDir::new("urzua-decider-group-unreadable");
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    std::fs::write(
        dir.join(PATH_1),
        "---\nTitle: x\n---\n# ADR-1: T\n\nprose\n",
    )
    .unwrap();
    std::fs::write(dir.join(CONFIG), config("Alice")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    std::fs::write(dir.join(PATH_1), ACCEPTED).unwrap();
    let out = run(&dir, &["check", "--base", "HEAD"], None);
    let f = findings(&out);
    assert_eq!(f.len(), 1, "{out:?}");
    assert!(f[0]["detail"].get("from").is_none(), "{}", f[0]);
}

#[test]
fn a_renamed_record_with_a_stable_id_keeps_its_committed_status_as_from() {
    let dir = common::TempDir::new("urzua-decider-group-sid");
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    let with_sid = |status: &str| {
        format!("---\nStable-Id: 01M6NWW8WX0N9Z2R86HX2E9SBM\nStatus: {status}\n---\n# ADR-1: T\n\nprose\n")
    };
    std::fs::write(dir.join(PATH_1), with_sid("Proposed")).unwrap();
    std::fs::write(dir.join(CONFIG), config("Alice")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    git(&dir, &["mv", PATH_1, "docs/adr/ADR-1-renamed.md"]);
    std::fs::write(dir.join("docs/adr/ADR-1-renamed.md"), with_sid("Accepted")).unwrap();
    git(&dir, &["add", "-A"]);
    let out = run(&dir, &["check", "--base", "HEAD"], None);
    let f = findings(&out);
    assert_eq!(f.len(), 1, "{out:?}");
    assert_eq!(f[0]["detail"]["from"], "Proposed", "{}", f[0]);
}

#[test]
fn a_base_config_that_does_not_load_still_reports_and_says_so() {
    let (dir, _) = fixture("unloadable", "Alice");
    std::fs::write(
        dir.join(CONFIG),
        format!("{}bogus_top_level_key: 1\n", config("Alice")),
    )
    .unwrap();
    git(&dir, &["commit", "-q", "-am", "unloadable"]);
    std::fs::write(dir.join(CONFIG), config("Alice")).unwrap();
    std::fs::write(dir.join(PATH_1), ACCEPTED).unwrap();
    let out = run(&dir, &["check", "--base", "HEAD"], None);
    assert_eq!(findings(&out).len(), 1, "{out:?}");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let notice = v["notices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["subject"] == RULE)
        .unwrap_or_else(|| panic!("no notice: {v}"));
    assert_eq!(notice["severity"], "warning", "{notice}");
}
