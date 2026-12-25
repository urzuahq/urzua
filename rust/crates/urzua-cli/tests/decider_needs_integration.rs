//! MILE-443: every `diff.decider-required` finding of a `--base` run names the
//! group that must approve, its logins, and the commit the table was read from,
//! or none of them where no commit holds that table. Real git repositories and
//! the real binary.

mod common;

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

const CONFIG: &str = ".urzua/config.yaml";
const ACCEPTED: &str = "docs/adr/ADR-1-a.md";
const PROPOSED: &str = "docs/adr/ADR-2-b.md";
const DELETED: &str = "docs/adr/ADR-3-c.md";
const GATED: &str = "ci/run.sh";
const CREATED: &str = "docs/waiver/WAIVER-1-a.md";
const RULE: &str = "diff.decider-required";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let at = dir.join(rel);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

fn record(status: &str) -> String {
    format!("---\nStatus: {status}\n---\n# ADR-1: T\n")
}

/// `reviewers` holds one more login than `maintainers`, so a table that is not
/// the one named shows.
fn config(mode: &str, logins: &str) -> String {
    format!("schema_version: 2\nrules: {{diff.decider-required: error}}\nrecord_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Status]\n    statuses: {{values: [Proposed, Accepted]}}\n  waiver:\n    dir: docs/waiver\n    required_fields: [Rule]\nauthority:\n  decider_table: {mode}\n  deciders:\n    maintainers: {{logins: [{logins}]}}\n    reviewers: {{logins: [{logins}, rita]}}\n  gates:\n    - {{type: adr, to: [Accepted], by: maintainers}}\n    - {{type: waiver, created: {{Rule: x}}, by: reviewers}}\n    - {{paths: [ci], by: maintainers}}\n")
}

/// The base revision, tagged `base`; the checkout is its own.
fn repo(name: &str, base_config: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-needs-{name}"));
    git(&dir, &["init", "-q"]);
    write(&dir, CONFIG, base_config);
    write(&dir, ACCEPTED, &record("Accepted"));
    write(&dir, PROPOSED, &record("Proposed"));
    write(&dir, DELETED, &record("Accepted"));
    write(&dir, GATED, "a\n");
    commit(&dir);
    git(&dir, &["tag", "base"]);
    dir
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "c"]);
}

/// One change of every kind the rule reports.
fn change_everything(dir: &Path) {
    write(dir, ACCEPTED, &record("Proposed"));
    write(dir, PROPOSED, &record("Accepted"));
    std::fs::remove_file(dir.join(DELETED)).unwrap();
    write(dir, GATED, "b\n");
    write(dir, CREATED, "---\nRule: x\n---\n# WAIVER-1: T\n");
}

fn id(dir: &Path, rev: &str) -> String {
    git(dir, &["rev-parse", rev])
}

fn check(dir: &Path, args: &[&str]) -> Value {
    let out = common::urzua()
        .args(args)
        .args(["check", "--base", "base"])
        .current_dir(dir)
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert!(v.get("error").is_none(), "{v}");
    v
}

/// As mallory, whom no table names.
fn check_with_actors(dir: &Path) -> Value {
    let actors = dir.join(".git/actors.json");
    std::fs::write(
        &actors,
        r#"{"schema": 1, "pr_author": "mallory", "approvers": []}"#,
    )
    .unwrap();
    let out = common::urzua()
        .args(["check", "--base", "base", "--actors"])
        .arg(&actors)
        .current_dir(dir)
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert!(v.get("error").is_none(), "{v}");
    v
}

/// Each finding of the rule as its file and its `needs`, sorted.
fn needs(v: &Value) -> Vec<(String, Option<Value>)> {
    let mut out: Vec<_> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == RULE)
        .map(|f| {
            (
                f["file"].as_str().unwrap().to_string(),
                f.get("needs").cloned(),
            )
        })
        .collect();
    out.sort_by_key(|(file, needs)| (file.clone(), needs.as_ref().map(Value::to_string)));
    out
}

fn by(group: &str, logins: &[&str], commit: &str) -> Option<Value> {
    Some(json!({"group": group, "logins": logins, "resolved_at": commit}))
}

fn all(logins: &[&str], commit: &str) -> Vec<(String, Option<Value>)> {
    let reviewers = [logins, &["rita"]].concat();
    [GATED, ACCEPTED, PROPOSED, DELETED, CREATED]
        .map(|file| {
            let needs = match file {
                CREATED => by("reviewers", &reviewers, commit),
                _ => by("maintainers", logins, commit),
            };
            (file.to_string(), needs)
        })
        .to_vec()
}

#[test]
fn every_kind_of_finding_names_the_table_it_was_judged_by() {
    for mode in ["base", "head"] {
        let dir = repo(&format!("kinds-{mode}"), &config(mode, "alice"));
        write(&dir, CONFIG, &config(mode, "alice, bob"));
        change_everything(&dir);
        commit(&dir);
        let want = match mode {
            "base" => all(&["alice"], &id(&dir, "base")),
            _ => all(&["alice", "bob"], &id(&dir, "HEAD")),
        };
        for v in [check(&dir, &[]), check_with_actors(&dir)] {
            assert_eq!(needs(&v), want, "{mode}: {v}");
        }
    }
}

#[test]
fn under_both_each_finding_names_its_own_tables_commit() {
    let dir = repo("both", &config("both", "alice"));
    write(&dir, CONFIG, &config("both", "alice, bob"));
    write(&dir, GATED, "b\n");
    commit(&dir);
    let base = by("maintainers", &["alice"], &id(&dir, "base"));
    let head = by("maintainers", &["alice", "bob"], &id(&dir, "HEAD"));
    let mut want = vec![(GATED.to_string(), base), (GATED.to_string(), head)];
    want.sort_by_key(|(_, needs)| needs.as_ref().map(Value::to_string));
    for v in [check(&dir, &[]), check_with_actors(&dir)] {
        assert_eq!(needs(&v), want, "{v}");
    }
}

#[test]
fn a_head_table_with_an_uncommitted_edit_names_no_commit() {
    for mode in ["head", "both"] {
        let dir = repo(&format!("edited-{mode}"), &config(mode, "alice"));
        write(&dir, GATED, "b\n");
        let text = config(mode, "alice");
        write(&dir, CONFIG, &format!("{text}# a comment\n"));
        let head = by("maintainers", &["alice"], &id(&dir, "HEAD"));
        for (_, found) in needs(&check(&dir, &[])) {
            assert_eq!(found, head, "{mode}: the table is as committed");
        }

        write(&dir, CONFIG, &config(mode, "alice, bob"));
        for stage in [false, true] {
            if stage {
                git(&dir, &["add", "-A"]);
            }
            let v = check(&dir, &[]);
            let mut want = vec![(GATED.to_string(), None)];
            if mode == "both" {
                want.push((GATED.to_string(), head.clone()));
            }
            assert_eq!(needs(&v), want, "{mode}, staged {stage}: {v}");
        }
    }
}

#[test]
fn a_configuration_no_commit_holds_names_no_commit() {
    let dir = repo("outside", &config("base", "alice"));
    write(&dir, GATED, "b\n");
    commit(&dir);
    let outside = common::TempDir::new("urzua-needs-outside-copy");
    write(&outside, "c.yaml", &config("base", "alice"));
    let copy = outside.join("c.yaml");
    let v = check(&dir, &["--config", copy.to_str().unwrap()]);
    assert_eq!(needs(&v), [(GATED.to_string(), None)], "{v}");

    write(&dir, "untracked.yaml", &config("head", "alice"));
    let v = check(&dir, &["--config", "untracked.yaml"]);
    let base = by("maintainers", &["alice"], &id(&dir, "base"));
    let want = [(GATED.to_string(), None), (GATED.to_string(), base)];
    assert_eq!(needs(&v), want, "{v}");
}

#[cfg(unix)]
#[test]
fn a_configuration_the_repository_only_links_to_names_no_commit() {
    let outside = common::TempDir::new("urzua-needs-linked-copy");
    write(&outside, "c.yaml", &config("base", "alice"));
    let dir = repo("linked", "");
    std::fs::remove_file(dir.join(CONFIG)).unwrap();
    std::os::unix::fs::symlink(outside.join("c.yaml"), dir.join(CONFIG)).unwrap();
    commit(&dir);
    git(&dir, &["tag", "-f", "base"]);
    write(&dir, GATED, "b\n");
    commit(&dir);
    let v = check(&dir, &[]);
    assert_eq!(needs(&v), [(GATED.to_string(), None)], "{v}");

    // Another configuration is named: the base's default one judges beside it.
    write(&dir, "other.yaml", &config("base", "alice"));
    commit(&dir);
    let v = check(&dir, &["--config", "other.yaml"]);
    let head = by("maintainers", &["alice"], &id(&dir, "HEAD"));
    let want = [(GATED.to_string(), None), (GATED.to_string(), head)];
    assert_eq!(needs(&v), want, "{v}");
}

/// A link nobody committed can lead to another file `HEAD` holds, whose table is
/// not the one `HEAD` has at the configuration's path.
#[cfg(unix)]
#[test]
fn a_link_nobody_committed_does_not_lead_to_the_heads_table() {
    let link = |dir: &Path, to: &str| {
        std::fs::remove_file(dir.join(CONFIG)).unwrap();
        std::os::unix::fs::symlink(to, dir.join(CONFIG)).unwrap();
    };
    for mode in ["head", "both"] {
        for linked_before in [false, true] {
            let dir = repo(&format!("link-{mode}"), &config(mode, "ann"));
            write(&dir, "examples/ann.yaml", &config(mode, "ann"));
            write(&dir, "examples/bob.yaml", &config(mode, "bob"));
            if linked_before {
                link(&dir, "../examples/ann.yaml");
            }
            commit(&dir);
            git(&dir, &["tag", "-f", "base"]);
            write(&dir, GATED, "b\n");
            commit(&dir);
            let base = by("maintainers", &["ann"], &id(&dir, "base"));
            let head = by("maintainers", &["ann"], &id(&dir, "HEAD"));
            let with = |head: Option<Value>| {
                let mut want = vec![(GATED.to_string(), head)];
                if mode == "both" {
                    want.push((GATED.to_string(), base.clone()));
                }
                want.sort_by_key(|(_, needs)| needs.as_ref().map(Value::to_string));
                want
            };
            assert_eq!(needs(&check(&dir, &[])), with(head), "{mode}");
            link(&dir, "../examples/bob.yaml");
            for staged in [false, true] {
                if staged {
                    git(&dir, &["add", "-A"]);
                }
                let v = check(&dir, &[]);
                assert_eq!(
                    needs(&v),
                    with(None),
                    "{mode} {linked_before} {staged}: {v}"
                );
            }
            commit(&dir);
            let head = by("maintainers", &["bob"], &id(&dir, "HEAD"));
            assert_eq!(needs(&check(&dir, &[])), with(head), "{mode}, committed");
        }
    }
}

/// The run goes on by the head's table, which a commit holds; the base's commit
/// is not named for a table nobody could read there.
#[test]
fn a_base_table_that_cannot_be_read_is_not_named() {
    let dir = repo("unreadable", "schema_version: 2\nunknown_key: 1\n");
    write(&dir, CONFIG, &config("head", "alice"));
    write(&dir, GATED, "b\n");
    commit(&dir);
    let v = check(&dir, &[]);
    let head = by("maintainers", &["alice"], &id(&dir, "HEAD"));
    assert_eq!(needs(&v), [(GATED.to_string(), head)], "{v}");
    write(&dir, CONFIG, &config("head", "alice, bob"));
    let v = check(&dir, &[]);
    assert_eq!(needs(&v), [(GATED.to_string(), None)], "{v}");
}

#[test]
fn a_path_under_two_gates_gives_a_finding_for_each_group() {
    let text = config("base", "alice") + "    - {paths: [ci/run.sh], by: reviewers}\n";
    let dir = repo("two", &text);
    write(&dir, GATED, "b\n");
    commit(&dir);
    let base = id(&dir, "base");
    let want = [
        (GATED.to_string(), by("maintainers", &["alice"], &base)),
        (
            GATED.to_string(),
            by("reviewers", &["alice", "rita"], &base),
        ),
    ];
    for v in [check(&dir, &[]), check_with_actors(&dir)] {
        assert_eq!(needs(&v), want, "{v}");
    }
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let at = |i: usize| u32::from(three.get(i).copied().unwrap_or(0));
        let n = (at(0) << 16) | (at(1) << 8) | at(2);
        for i in 0..4 {
            let c = A[(n >> (18 - 6 * i)) as usize & 63];
            out.push(if i <= three.len() { c as char } else { '=' });
        }
    }
    out
}

#[test]
fn judge_prints_the_same_object_on_its_own_rule() {
    let dir = repo("judge", &config("base", "alice"));
    let head = id(&dir, "HEAD");
    for base in [Value::Null, json!(head)] {
        let content = base64(record("Accepted").as_bytes());
        let query = json!({"schema": 1, "query": "judge", "base": base, "person": null,
            "paths": [{"path": PROPOSED, "content": content}]});
        let mut child = common::urzua()
            .arg("judge")
            .current_dir(&dir)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        common::write_stdin(&mut child, &query.to_string());
        let out = child.wait_with_output().unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        let findings = v["findings"].as_array().unwrap_or_else(|| panic!("{v}"));
        assert_eq!(findings.len(), 1, "{v}");
        assert_eq!(findings[0]["rule"], "status.decider-group-needed", "{v}");
        let needed = by("maintainers", &["alice"], &head);
        assert_eq!(findings[0].get("needs"), needed.as_ref(), "{v}");
    }
}
