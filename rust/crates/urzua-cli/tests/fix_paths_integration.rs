//! MILE-159: `urzua fix [PATHS...]` examines and repairs only those paths.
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

const CONFIG: &str = "schema_version: 2\nrules: {embodiment.consistency: error}\n\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: []\n";

fn record(n: u32, embodiment: &str) -> String {
    format!(
        "---\nEmbodiment: {embodiment}\nRealized-by: code:src/a.rs\n---\n# ADR-{n}: T\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n"
    )
}

/// Two records, both stating `Not started` against an implemented locator,
/// so each has one pending repair.
fn fixture(name: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-fix-paths-{name}"));
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join("docs/other")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(dir.join("docs/adr/ADR-1-a.md"), record(1, "Not started")).unwrap();
    std::fs::write(dir.join("docs/adr/ADR-2-b.md"), record(2, "Not started")).unwrap();
    commit_all(&dir);
    dir
}

#[test]
fn a_path_limits_the_examination_and_the_repairs_to_that_record() {
    let dir = fixture("one");
    let all = json(&run_urzua(&dir, &["fix"]));
    assert_eq!(all["repairs"].as_array().unwrap().len(), 2, "{all}");

    let v = json(&run_urzua(&dir, &["fix", "docs/adr/ADR-1-a.md"]));
    assert_eq!(v["status"], "repairs-available", "{v}");
    let repairs = v["repairs"].as_array().unwrap();
    assert_eq!(repairs.len(), 1, "{v}");
    assert_eq!(repairs[0]["record"], "docs/adr/ADR-1-a.md", "{v}");
    assert_eq!(v["population"]["examined"], 1, "{v}");
}

#[test]
fn a_directory_path_selects_every_record_under_it() {
    let dir = fixture("dir");
    let v = json(&run_urzua(&dir, &["fix", "docs/adr"]));
    assert_eq!(v["repairs"].as_array().unwrap().len(), 2, "{v}");
}

#[test]
fn a_path_matching_no_record_is_reported_not_skipped() {
    let dir = fixture("nomatch");
    let v_out = run_urzua(&dir, &["fix", "docs/other", "docs/adr/ADR-9-missing.md"]);
    let v = json(&v_out);
    assert_eq!(v["status"], "partial-failure", "{v}");
    assert_eq!(v_out.status.code(), Some(1), "{v}");
    let failed = v["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 2, "{v}");
    assert!(
        failed[0]["error"]
            .as_str()
            .unwrap()
            .contains("matched no record"),
        "{v}"
    );
}

#[test]
fn apply_with_a_path_writes_only_that_record() {
    let dir = fixture("apply");
    let out = run_urzua(
        &dir,
        &[
            "fix",
            "docs/adr/ADR-2-b.md",
            "--apply",
            "--force",
            "--by",
            "me",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let a = std::fs::read_to_string(dir.join("docs/adr/ADR-1-a.md")).unwrap();
    let b = std::fs::read_to_string(dir.join("docs/adr/ADR-2-b.md")).unwrap();
    assert!(a.contains("Embodiment: Not started"), "{a}");
    assert!(b.contains("Embodiment: Implemented"), "{b}");
}

#[test]
fn ids_outside_the_given_paths_are_reported_as_matching_no_repair() {
    let dir = fixture("ids");
    let v = json(&run_urzua(
        &dir,
        &[
            "fix",
            "docs/adr/ADR-1-a.md",
            "--apply",
            "--ids",
            "docs/adr/ADR-2-b.md",
            "--by",
            "me",
        ],
    ));
    assert_eq!(v["status"], "partial-failure", "{v}");
    let b = std::fs::read_to_string(dir.join("docs/adr/ADR-2-b.md")).unwrap();
    assert!(b.contains("Not started"), "{b}");
}

#[test]
fn ids_without_apply_narrow_the_dry_run_report_observed_failing() {
    let dir = fixture("ids-detect");
    let v = json(&run_urzua(&dir, &["fix", "--ids", "docs/adr/ADR-2-b.md"]));
    assert_eq!(v["status"], "repairs-available", "{v}");
    let repairs = v["repairs"].as_array().unwrap();
    assert_eq!(repairs.len(), 1, "{v}");
    assert_eq!(repairs[0]["record"], "docs/adr/ADR-2-b.md", "{v}");
}

#[test]
fn an_unknown_ids_entry_without_apply_is_a_failure_naming_it_observed_failing() {
    let dir = fixture("ids-detect-unknown");
    let out = run_urzua(&dir, &["fix", "--ids", "docs/adr/ADR-9-nope.md"]);
    let v = json(&out);
    assert_eq!(v["status"], "partial-failure", "{v}");
    assert_eq!(out.status.code(), Some(1), "{v}");
    let error = v["failed"][0]["error"].as_str().unwrap();
    assert!(error.contains("ADR-9-nope"), "{v}");
    assert!(error.contains("matched no pending repair"), "{v}");
    assert!(v["repairs"].as_array().unwrap().is_empty(), "{v}");
}

#[test]
fn force_by_and_actor_without_apply_are_usage_errors_observed_failing() {
    let dir = fixture("flags-detect");
    for args in [
        ["fix", "--force", "", ""],
        ["fix", "--by", "me", ""],
        ["fix", "--actor", "human", ""],
    ] {
        let args: Vec<&str> = args.into_iter().filter(|a| !a.is_empty()).collect();
        let out = run_urzua(&dir, &args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        let v = json(&out);
        assert!(
            v["error"].as_str().unwrap_or_default().contains("--apply"),
            "{args:?}: {v}"
        );
    }
    let a = std::fs::read_to_string(dir.join("docs/adr/ADR-1-a.md")).unwrap();
    assert!(a.contains("Not started"), "{a}");
}

#[test]
fn a_record_under_a_path_gate_is_refused_to_an_agent_and_written_for_a_person_in_its_group() {
    let dir = fixture("gated");
    common::gate_paths(&dir, &["docs/adr/ADR-1-a.md"]);
    let before = std::fs::read_to_string(dir.join("docs/adr/ADR-1-a.md")).unwrap();
    let run = |login: &str, actor: &str| {
        let gh = common::gh_login_dir(login);
        let mut cmd = common::urzua_as(&gh);
        cmd.current_dir(&dir);
        let out = cmd
            .args([
                "fix",
                "--apply",
                "--ids",
                "docs/adr/ADR-1-a.md",
                "--actor",
                actor,
            ])
            .output()
            .unwrap();
        json(&out)
    };
    for (login, actor) in [("lead", "agent"), ("other", "human")] {
        let v = run(login, actor);
        assert_eq!(v["status"], "partial-failure", "{v}");
        let error = v["failed"][0]["error"].as_str().unwrap();
        assert!(
            error.contains("path gate")
                && error.contains("'leads' (lead)")
                && error.contains("--actor human"),
            "{error}"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("docs/adr/ADR-1-a.md")).unwrap(),
            before
        );
    }
    let v = run("lead", "human");
    assert_eq!(v["status"], "applied", "{v}");
    assert_ne!(
        std::fs::read_to_string(dir.join("docs/adr/ADR-1-a.md")).unwrap(),
        before
    );
}

#[test]
fn without_a_path_gate_an_agent_fix_applies_as_before() {
    let dir = fixture("ungated");
    let v = json(&run_urzua(
        &dir,
        &[
            "fix",
            "--apply",
            "--ids",
            "docs/adr/ADR-1-a.md",
            "--by",
            "t",
            "--actor",
            "agent",
        ],
    ));
    assert_eq!(v["status"], "applied", "{v}");
}

#[test]
fn fix_help_names_every_repair_and_mode_it_applies() {
    let out = common::urzua().args(["fix", "--help"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let about = text.split("Usage:").next().unwrap();
    for needed in [
        "the `Status` the delivery evidence implies",
        "missing inverse",
        "`--rebaseline`",
        "`--pin`",
        "`--conflicts`",
        "`--from-commit`",
        "closing trailers",
    ] {
        assert!(about.contains(needed), "fix --help omits {needed}: {about}");
    }
    assert!(!text.contains("only drift tier implemented"), "{text}");
    assert!(!text.contains("only tier 1 (Embodiment) exists"), "{text}");
}

#[test]
fn a_reason_without_a_mode_that_takes_one_names_every_mode_that_does() {
    let out = common::urzua()
        .args(["fix", "--reason", "x"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stdout);
    for mode in ["--rebaseline", "--pin", "--from-commit"] {
        assert!(err.contains(mode), "refusal omits {mode}: {err}");
    }
}
