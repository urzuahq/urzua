//! BUG-318: a base named in short has to name one thing. git would take the first
//! of several refs that carry the name; urzua refuses and says which full name to
//! pass. A full ref and a whole commit id mean what they say.

mod common;

use std::path::Path;
use std::process::Command;

const ADR: &str = "docs/adr/ADR-1-a.md";
const CONFIG: &str = "schema_version: 2\nrules: {diff.decider-required: error}\nrecord_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Status]\n    statuses: {values: [Proposed, Accepted]}\nauthority:\n  decider_table: base\n  deciders:\n    m: {logins: [Alice]}\n  gates:\n    - {type: adr, to: [Accepted], by: m}\n";

fn git(dir: &Path, args: &[&str]) -> String {
    let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let out = Command::new("git")
        .args(who)
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn record(status: &str) -> String {
    format!("---\nStatus: {status}\n---\n# ADR-1: T\n")
}

/// `refs/remotes/origin/main` at the first commit, `HEAD` one gated move later.
fn repo(name: &str) -> (common::TempDir, String) {
    let dir = common::TempDir::new(&format!("urzua-base-name-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q", "-b", "work"]);
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    std::fs::write(dir.join(ADR), record("Proposed")).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    let base = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["update-ref", "refs/remotes/origin/main", &base]);
    std::fs::write(dir.join(ADR), record("Accepted")).unwrap();
    git(&dir, &["commit", "-q", "-am", "head"]);
    (dir, base)
}

fn urzua(dir: &Path, args: &[&str]) -> (i32, serde_json::Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let v = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    (out.status.code().unwrap(), v)
}

fn check(dir: &Path, base: &str) -> (i32, serde_json::Value) {
    let actors = dir.join(".git/actors.json");
    let text = r#"{"schema": 1, "pr_author": "mallory", "approvers": []}"#;
    std::fs::write(&actors, text).unwrap();
    let actors = actors.to_str().unwrap();
    urzua(dir, &["check", "--base", base, "--actors", actors])
}

#[test]
fn a_short_base_that_names_two_refs_is_refused_wherever_they_point() {
    for (name, at, second) in [
        ("tag", "HEAD", "refs/tags/origin/main"),
        ("branch", "HEAD", "refs/heads/origin/main"),
        (
            "same-commit",
            "refs/remotes/origin/main",
            "refs/tags/origin/main",
        ),
    ] {
        let (dir, _) = repo(name);
        assert_eq!(check(&dir, "origin/main").0, 1, "{name}: one ref");
        git(&dir, &["update-ref", second, at]);
        let (code, v) = check(&dir, "origin/main");
        assert_eq!((code, v["status"].as_str()), (2, Some("not-run")), "{v}");
        let error = v["error"].as_str().unwrap();
        for said in [second, "refs/remotes/origin/main", "pass the full name"] {
            assert!(error.contains(said), "{name}: {error}");
        }
        let (code, v) = check(&dir, "refs/remotes/origin/main");
        assert_eq!(code, 1, "{name}, the full ref: {v}");
        let (code, v) = check(&dir, "origin/main~0");
        assert_eq!(code, 2, "{name}, with a suffix: {v}");
    }
}

#[test]
fn a_full_ref_and_a_commit_id_mean_what_they_say_whatever_refs_are_called() {
    let (dir, base) = repo("exact");
    for named in [
        format!("refs/heads/{base}"),
        format!("refs/tags/{base}"),
        "refs/heads/refs/remotes/origin/main".to_string(),
        "refs/tags/HEAD".to_string(),
    ] {
        git(&dir, &["update-ref", &named, "HEAD"]);
    }
    for given in [
        base.as_str(),
        "refs/remotes/origin/main",
        "HEAD~1",
        "origin/main",
    ] {
        let (code, v) = check(&dir, given);
        assert_eq!(code, 1, "{given}: {v}");
    }
    assert_eq!(check(&dir, "HEAD").0, 0);
    let short = &base[..10];
    assert_eq!(check(&dir, short).0, 1, "an abbreviated id");
    git(
        &dir,
        &["update-ref", &format!("refs/heads/{short}"), "HEAD"],
    );
    let (code, v) = check(&dir, short);
    assert_eq!(code, 2, "a ref named like an abbreviated id: {v}");
    let (code, v) = check(&dir, "refs/remotes/origin/gone");
    assert_eq!(code, 2, "{v}");
}

#[test]
fn every_command_that_takes_a_revision_refuses_an_ambiguous_one() {
    let (dir, _) = repo("others");
    git(&dir, &["update-ref", "refs/tags/origin/main", "HEAD"]);
    let ids = ["--ids", ADR];
    for args in [
        &[
            "fix",
            "--rebaseline",
            "--base",
            "origin/main",
            "--apply",
            "--reason",
            "checked against the source",
            "--by",
            "x",
            "--actor",
            "agent",
            ids[0],
            ids[1],
        ][..],
        &["board", "--ref", "origin/main"],
        &["fix", "--from-commit", "origin/main"],
        &["check", "--stdin-path", ADR, "--at", "origin/main"],
    ] {
        let (code, v) = urzua(&dir, args);
        assert_eq!(code, 2, "{args:?}: {v}");
        assert!(
            v.to_string().contains("more than one thing"),
            "{args:?}: {v}"
        );
    }
}
