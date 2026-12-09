//! A repository declares commit trailers as a claim source for
//! `claim.status-agreement`, read over the `--base` range. Each case runs the
//! real binary over a scratch repository with two commits.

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

const TYPES: &str = "record_types:\n  milestone:\n    dir: \"docs/milestones\"\n    prefix: \"MILE\"\n    required_fields: [\"Status\"]\n    header_shape: \"yaml-frontmatter\"\n    statuses:\n      values: [Planned, Done]\n      success: [Done]\n";

fn config(claim_options: &str) -> String {
    format!(
        "schema_version: 2\nrules:\n  claim.status-agreement:\n    level: error\n    claim_paths: [\".changeset\"]\n    closed_statuses: [\"Done\"]\n{claim_options}\n{TYPES}"
    )
}

const MILESTONE: &str = "docs/milestones/MILE-1-first.md";

fn milestone(status: &str) -> String {
    format!("---\nStatus: {status}\n---\n# 1 — First\n")
}

/// A repository with `MILE-1` Planned on `main`, then one commit on a branch
/// carrying `Closes: MILE-1`, with `MILE-1` left as it was or moved to Done.
fn repo(name: &str, claim_options: &str, moves_to_done: bool) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-claim-trailer-{name}"));
    std::fs::create_dir_all(dir.join("docs/milestones")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(dir.join(".urzua/config.yaml"), config(claim_options)).unwrap();
    std::fs::write(dir.join(MILESTONE), milestone("Planned")).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    git(&dir, &["checkout", "-q", "-b", "work"]);
    std::fs::write(dir.join("work.txt"), "work\n").unwrap();
    if moves_to_done {
        std::fs::write(dir.join(MILESTONE), milestone("Done")).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(
        &dir,
        &["commit", "-q", "-m", "Do the work\n\nCloses: MILE-1"],
    );
    dir
}

fn check_base(dir: &Path) -> serde_json::Value {
    let out = common::urzua()
        .args(["check", "--base", "main"])
        .current_dir(dir)
        .output()
        .expect("urzua should run");
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {stdout}"))
}

fn claim_findings(report: &serde_json::Value) -> Vec<&serde_json::Value> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "claim.status-agreement")
        .collect()
}

const TRAILERS: &str = "    trailers: [Closes, Implements]\n";

#[test]
fn a_declared_trailer_naming_a_record_that_stays_planned_is_a_finding_observed_failing() {
    let dir = repo("planned", TRAILERS, false);
    let report = check_base(&dir);
    let found = claim_findings(&report);
    assert_eq!(found.len(), 1, "{report}");
    let message = found[0]["message"].as_str().unwrap();
    assert!(
        message.contains("claims to close MILE-1, but MILE-1 has Status Planned"),
        "{message}"
    );
    assert!(
        found[0]["file"].as_str().unwrap().starts_with("commit "),
        "{report}"
    );
}

#[test]
fn the_same_trailer_is_clean_once_the_change_moves_the_record_to_done_observed_failing() {
    let dir = repo("done", TRAILERS, true);
    let report = check_base(&dir);
    assert!(claim_findings(&report).is_empty(), "{report}");
}

#[test]
fn a_trailer_key_the_config_does_not_declare_is_not_read() {
    let dir = repo("other-key", "    trailers: [Implements]\n", false);
    let report = check_base(&dir);
    assert!(claim_findings(&report).is_empty(), "{report}");
}

#[test]
fn the_notice_counts_the_commits_read_not_only_the_claims_found_observed_failing() {
    let dir = repo("counted", "    trailers: [Implements]\n", false);
    let report = check_base(&dir);
    assert!(claim_findings(&report).is_empty(), "{report}");
    let text = report.to_string();
    assert!(text.contains("read 1 commit(s) since"), "{report}");
    assert!(text.contains("0 commit trailer claim(s)"), "{report}");
}

#[test]
fn a_config_without_the_option_reads_no_trailer_observed_failing() {
    let dir = repo("undeclared", "", false);
    let report = check_base(&dir);
    assert!(claim_findings(&report).is_empty(), "{report}");
    assert!(
        !report.to_string().contains("commit trailer"),
        "no commit was read, so nothing about trailers is reported: {report}"
    );
}

#[test]
fn trailers_declared_without_a_base_say_that_no_commit_was_read() {
    let dir = repo("no-base", TRAILERS, false);
    let out = common::urzua()
        .arg("check")
        .current_dir(&dir)
        .output()
        .unwrap();
    let report: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).unwrap();
    assert!(claim_findings(&report).is_empty(), "{report}");
    assert!(
        report.to_string().contains("no commit message was read"),
        "{report}"
    );
}

#[test]
fn a_blank_or_malformed_trailer_key_is_refused_at_load() {
    for bad in ["[]", "['Closes:']", "[Closes, closes]"] {
        let dir = repo("bad", &format!("    trailers: {bad}\n"), false);
        let out = common::urzua()
            .args(["check", "--base", "main"])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{bad} should be refused");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("trailers")
                || String::from_utf8_lossy(&out.stdout).contains("trailers"),
            "{bad}: {out:?}"
        );
    }
}
