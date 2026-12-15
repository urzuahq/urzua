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
    format!(
        "schema_version: 2\nrules: {{header.required-fields: error}}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    statuses:\n      values: [Proposed, Accepted, Rejected]\nauthority:\n  deciders:\n    maintainers: {{logins: [{logins}]}}\n  gates:\n    - {{type: adr, to: [Accepted, Rejected], by: maintainers}}\n"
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
