//! A hook declared `off` is one the repository chooses not to wire (`MILE-211`):
//! `doctor` stays quiet about it, `hooks install` writes nothing for it, and
//! `hooks run` says it is off instead of doing nothing.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const CONFIG: &str = "schema_version: 2\nrules: {header.required-fields: error}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [Status]\n";
const BROKEN: &str = "---\nDate: 2026-01-01\n---\n# B\n";

fn fixture(name: &str, hooks: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-hooks-off-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    std::fs::write(dir.join(".urzua/config.yaml"), format!("{CONFIG}{hooks}")).unwrap();
    std::fs::write(
        dir.join("docs/adr/ADR-1-a.md"),
        "---\nStatus: Draft\n---\n# A\n",
    )
    .unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "--no-verify", "-m", "fixture"]);
    dir
}

fn urzua(dir: &Path, args: &[&str]) -> (i32, serde_json::Value) {
    let out = common::urzua()
        .args(args)
        .env("URZUA_BIN", env!("CARGO_BIN_EXE_urzua"))
        .current_dir(dir)
        .output()
        .unwrap();
    let json = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "urzua {args:?} printed no JSON: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code().unwrap(), json)
}

fn hook_check(dir: &Path, layer: &str) -> serde_json::Value {
    let (_, doctor) = urzua(dir, &["doctor"]);
    doctor["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["check"] == "hook-wired" && c["layer"] == layer)
        .cloned()
        .unwrap_or_else(|| panic!("no hook-wired check for {layer}: {doctor}"))
}

fn states(report: &serde_json::Value) -> Vec<String> {
    let mut all: Vec<String> = report["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            format!(
                "{}={}",
                i["hook"].as_str().unwrap(),
                i["state"].as_str().unwrap()
            )
        })
        .collect();
    all.sort();
    all
}

#[test]
fn doctor_warns_for_a_missing_pre_push_unless_the_hook_is_declared_off() {
    let dir = fixture("doctor", "");
    let (code, _) = urzua(&dir, &["hooks", "install"]);
    assert_eq!(code, 0);
    std::fs::remove_file(dir.join(".git/hooks/pre-push")).unwrap();
    assert_eq!(hook_check(&dir, "pre-push")["status"], "warn");

    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!("{CONFIG}hooks:\n  pre-push: off\n"),
    )
    .unwrap();
    let check = hook_check(&dir, "pre-push");
    assert_eq!(check["status"], "ok", "{check}");
    assert_eq!(check["state"], "off", "{check}");
    assert!(
        check["message"].as_str().unwrap().contains("off"),
        "{check}"
    );
    assert_eq!(hook_check(&dir, "pre-commit")["status"], "ok");
}

#[test]
fn doctor_still_warns_for_a_pre_commit_that_is_not_wired_when_pre_push_is_off() {
    let dir = fixture("doctor-commit", "hooks:\n  pre-push: off\n");
    let check = hook_check(&dir, "pre-commit");
    assert_eq!(check["status"], "warn", "{check}");
}

#[test]
fn install_writes_no_hook_declared_off_and_says_so() {
    let dir = fixture("install", "hooks:\n  pre-push: off\n");
    let (code, report) = urzua(&dir, &["hooks", "install"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(states(&report), ["pre-commit=created", "pre-push=off"]);
    assert!(dir.join(".git/hooks/pre-commit").is_file());
    assert!(!dir.join(".git/hooks/pre-push").exists());
    let (code, status) = urzua(&dir, &["hooks", "status"]);
    assert_eq!(code, 0, "{status}");
    assert_eq!(states(&status), ["pre-commit=ok", "pre-push=off"]);
}

#[test]
fn the_mapping_form_declares_a_hook_off_too() {
    let dir = fixture("mapping", "hooks:\n  pre-push: {managed: off}\n");
    let (_, report) = urzua(&dir, &["hooks", "install"]);
    assert_eq!(states(&report), ["pre-commit=created", "pre-push=off"]);
}

#[test]
fn run_reports_a_hook_declared_off_and_does_not_check() {
    let dir = fixture("run", "hooks:\n  pre-push: off\n");
    std::fs::write(dir.join("docs/adr/ADR-2-b.md"), BROKEN).unwrap();
    let out = common::urzua()
        .args(["hooks", "run", "pre-push"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains("pre-push is declared off (hooks.pre-push: off)")
            && stderr.contains("nothing was checked"),
        "{stderr}"
    );
    assert!(out.stdout.is_empty(), "{out:?}");
}

#[test]
fn the_framework_stanza_leaves_out_a_hook_declared_off() {
    let dir = fixture("framework", "hooks:\n  pre-push: off\n");
    std::fs::write(
        dir.join(".pre-commit-config.yaml"),
        "repos:\n  - repo: https://example.com/hooks\n    rev: v1\n    hooks:\n      - id: trailing-whitespace\n",
    )
    .unwrap();
    let (code, report) = urzua(&dir, &["hooks", "install", "--write-config"]);
    assert_eq!(code, 0, "{report}");
    let text = std::fs::read_to_string(dir.join(".pre-commit-config.yaml")).unwrap();
    assert!(text.contains("id: urzua-pre-commit"), "{text}");
    assert!(!text.contains("urzua-pre-push"), "{text}");
}

fn write_exec(path: &Path, content: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

const FRAMEWORK: &str = "repos:\n  - repo: https://example.com/hooks\n    rev: v1\n    hooks:\n      - id: trailing-whitespace\n";

fn hand_written_entry(hooks: &[&str]) -> String {
    let mut text = FRAMEWORK.to_string();
    for hook in hooks {
        text.push_str(&format!(
            "      - id: urzua-{hook}\n        entry: urzua hooks run {hook}\n"
        ));
    }
    text
}

#[test]
fn the_framework_layout_does_not_ask_for_a_hook_declared_off() {
    let dir = fixture("framework-wiring", "hooks:\n  pre-push: off\n");
    std::fs::write(dir.join(".pre-commit-config.yaml"), FRAMEWORK).unwrap();
    let (code, report) = urzua(&dir, &["hooks", "install", "--write-config"]);
    assert_eq!(code, 0, "{report}");
    write_exec(
        &dir.join(".git/hooks/pre-commit"),
        "#!/bin/sh\n# framework script\n",
    );
    let check = hook_check(&dir, "pre-push");
    assert_eq!(check["status"], "ok", "{check}");
    assert_eq!(check["state"], "off", "{check}");
    assert_eq!(hook_check(&dir, "pre-commit")["status"], "ok");
}

#[test]
fn an_unpointed_hooks_path_does_not_ask_for_a_hook_declared_off() {
    let dir = fixture("pointer", "hooks:\n  path: tools/hooks\n  pre-push: off\n");
    let push = hook_check(&dir, "pre-push");
    assert_eq!(push["status"], "ok", "{push}");
    assert_eq!(push["state"], "off", "{push}");
    let commit = hook_check(&dir, "pre-commit");
    assert_eq!(commit["status"], "warn", "{commit}");
    assert_eq!(commit["state"], "not-pointed", "{commit}");
}

#[test]
fn a_hand_written_framework_entry_is_wired_without_the_hook_declared_off() {
    let dir = fixture("framework-declared", "hooks:\n  pre-push: off\n");
    std::fs::write(
        dir.join(".pre-commit-config.yaml"),
        hand_written_entry(&["pre-commit"]),
    )
    .unwrap();
    let (code, report) = urzua(&dir, &["hooks", "install", "--write-config"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(states(&report), ["pre-commit-framework=wired"]);
}

#[test]
fn the_framework_install_command_leaves_out_a_hook_declared_off() {
    let dir = fixture("framework-install", "hooks:\n  pre-push: off\n");
    std::fs::write(
        dir.join(".pre-commit-config.yaml"),
        hand_written_entry(&["pre-commit"]),
    )
    .unwrap();
    let (_, report) = urzua(&dir, &["hooks", "install", "--write-config"]);
    let next = report["next_action"].as_str().unwrap_or_default();
    assert!(
        next.contains("--hook-type pre-commit") && !next.contains("pre-push"),
        "{report}"
    );
}

#[test]
fn verify_does_not_run_a_hook_declared_off_and_does_not_fail_for_it() {
    let dir = fixture(
        "verify",
        "hooks:\n  pre-push: off\n  pre-commit: {managed: declared}\n",
    );
    let hook = dir.join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        "#!/bin/sh\nexec \"${URZUA_BIN:-urzua}\" hooks run pre-commit\n",
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (_, report) = urzua(&dir, &["hooks", "verify", "--run"]);
    let push = report["hooks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["hook"] == "pre-push")
        .unwrap();
    assert_eq!(push["managed"], "off", "{report}");
    assert!(push["reached"].is_null(), "{report}");
    assert!(
        push["note"].as_str().unwrap().contains("declared off"),
        "{report}"
    );
    assert_ne!(report["status"], "unreached", "{report}");
}

#[test]
fn a_hook_cannot_be_off_and_name_a_command() {
    let dir = fixture(
        "conflict",
        "hooks:\n  pre-push: {command: [check], managed: off}\n",
    );
    let (code, report) = urzua(&dir, &["hooks", "status"]);
    assert_eq!(code, 2, "{report}");
    assert!(
        report
            .to_string()
            .contains("'pre-push' is off and also names a command"),
        "{report}"
    );
}

#[test]
fn a_word_other_than_off_is_rejected_naming_it() {
    let dir = fixture("word", "hooks:\n  pre-push: on\n");
    let (code, report) = urzua(&dir, &["hooks", "status"]);
    assert_eq!(code, 2, "{report}");
    assert!(report.to_string().contains("not `on`"), "{report}");
}
