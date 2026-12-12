//! `MILE-227`, `ADR-79`: `urzua audit` is gone, and `check` is what a caller moves to.

mod common;

use std::path::Path;
use std::process::Output;

const CONFIG: &str = "schema_version: 2\nrules: {header.required-fields: error}\n\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    header_shape: \"yaml-frontmatter\"\n";

fn repo(name: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-audit-removed-{name}"));
    common::git(&dir, &["init", "-q"]);
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    std::fs::write(
        dir.join("docs/adr/ADR-1-x.md"),
        "---\nStatus: Accepted\n---\n# ADR-1 — x\n",
    )
    .unwrap();
    dir
}

fn run(dir: &Path, args: &[&str]) -> Output {
    common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run")
}

#[test]
fn audit_is_an_unknown_command_that_names_check() {
    let dir = repo("unknown");
    let out = run(&dir, &["audit"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["status"], "not-run", "{json}");
    let error = json["error"].as_str().unwrap();
    assert!(error.contains("unrecognized subcommand 'audit'"), "{error}");
    assert!(error.contains("urzua check"), "{error}");
}

#[test]
fn another_unknown_command_gets_no_replacement_hint() {
    let dir = repo("other");
    let out = run(&dir, &["audit-not"]);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let error = json["error"].as_str().unwrap();
    assert!(error.contains("unrecognized subcommand"), "{error}");
    assert!(!error.contains("urzua check"), "{error}");
}

#[test]
fn describe_and_help_list_no_audit() {
    let dir = repo("describe");
    let out = run(&dir, &["describe"]);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let names: Vec<&str> = json["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"check"), "{names:?}");
    assert!(!names.contains(&"audit"), "{names:?}");
    let help = String::from_utf8_lossy(&run(&dir, &["--help"]).stdout).to_string();
    assert!(
        !help.lines().any(|l| l.trim_start().starts_with("audit")),
        "{help}"
    );
}

#[test]
fn a_hook_that_runs_audit_is_refused_and_names_check() {
    let dir = repo("hook");
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!("{CONFIG}hooks:\n  pre-commit: [audit]\n"),
    )
    .unwrap();
    let out = run(&dir, &["hooks", "status"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.contains("'pre-commit' must run `check`"), "{text}");
    assert!(!text.contains("alias"), "{text}");
}
