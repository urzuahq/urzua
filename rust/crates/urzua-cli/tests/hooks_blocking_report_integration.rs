//! A git hook that runs urzua prints urzua's own report, one JSON object on
//! one line of stderr, and nothing else (`ADR-107` item 1, `MILE-368`).

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

const CONFIG: &str = "schema_version: 2\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    header_shape: yaml-frontmatter\n    required_fields: [\"Status\"]\nrules:\n  header.required-fields: error\n";
const BROKEN: &str = "---\nDate: 2026-01-01\n---\n# B\n";

fn fixture(name: &str, extra: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-hook-report-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    std::fs::write(dir.join(".urzua/config.yaml"), format!("{CONFIG}{extra}")).unwrap();
    std::fs::write(
        dir.join("docs/adr/ADR-1-a.md"),
        "---\nStatus: Draft\n---\n# A\n",
    )
    .unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "--no-verify", "-m", "fixture"]);
    dir
}

fn urzua(dir: &Path, args: &[&str]) -> Output {
    common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn plant(dir: &Path) {
    std::fs::write(dir.join("docs/adr/ADR-2-b.md"), BROKEN).unwrap();
    common::git(dir, &["add", "-A"]);
}

/// What `urzua check ARGS` itself prints in `dir`.
fn check(dir: &Path, args: &[&str]) -> Value {
    let out = urzua(dir, &[&["check"], args].concat());
    serde_json::from_slice(&out.stdout).unwrap()
}

/// `stderr` is `report` on one line, and nothing else.
fn assert_only_the_report(stderr: &[u8], report: &Value, what: &str) {
    let text = std::str::from_utf8(stderr).unwrap();
    assert_eq!(text.lines().count(), 1, "{what}: {text}");
    let printed: Value =
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{what}: {e}: {text}"));
    assert_eq!(&printed, report, "{what}");
}

fn assert_blocks(report: &Value) {
    assert_eq!(
        report["findings"][0]["rule"], "header.required-fields",
        "{report}"
    );
}

#[test]
fn a_blocking_hooks_run_prints_only_the_report_of_the_check_it_ran() {
    let dir = fixture("run", "");
    plant(&dir);
    for (hook, args) in [
        ("pre-commit", &["--base", "HEAD"] as &[&str]),
        ("pre-push", &[]),
    ] {
        let report = check(&dir, args);
        assert_blocks(&report);
        let out = urzua(&dir, &["hooks", "run", hook]);
        assert_eq!(out.status.code(), Some(1), "{hook}: {out:?}");
        assert!(out.stdout.is_empty(), "{hook}: {out:?}");
        assert_only_the_report(&out.stderr, &report, hook);
    }
}

#[test]
fn a_commit_the_installed_hook_blocks_prints_only_the_report() {
    let dir = fixture("commit", "");
    let out = urzua(&dir, &["hooks", "install"]);
    assert!(out.status.success(), "{out:?}");
    plant(&dir);
    let report = check(&dir, &["--base", "HEAD"]);
    assert_blocks(&report);
    let out = common::isolated_git()
        .args(["commit", "-q", "-m", "x"])
        .env("URZUA_BIN", env!("CARGO_BIN_EXE_urzua"))
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert_only_the_report(&out.stderr, &report, "commit");
}

#[test]
fn the_installed_pre_push_hook_prints_only_the_report_when_it_blocks() {
    let dir = fixture("push", "");
    let out = urzua(&dir, &["hooks", "install"]);
    assert!(out.status.success(), "{out:?}");
    plant(&dir);
    let report = check(&dir, &[]);
    assert_blocks(&report);
    // The hook file itself: a real push adds git's own "failed to push" line.
    let out = Command::new(dir.join(".git/hooks/pre-push"))
        .env("URZUA_BIN", env!("CARGO_BIN_EXE_urzua"))
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert_only_the_report(&out.stderr, &report, "push");
}

#[test]
fn a_clean_run_prints_only_the_report_and_only_under_print_success() {
    let quiet = fixture("quiet", "");
    let out = urzua(&quiet, &["hooks", "run", "pre-push"]);
    assert!(out.status.success(), "{out:?}");
    assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");

    let dir = fixture("success", "hooks:\n  print_success: true\n");
    let report = check(&dir, &[]);
    assert_eq!(report["status"], "ok", "{report}");
    let out = urzua(&dir, &["hooks", "run", "pre-push"]);
    assert!(out.status.success(), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert_only_the_report(&out.stderr, &report, "clean");
}

#[test]
fn hooks_verify_carries_the_report_the_hook_printed() {
    let dir = fixture("verify", "");
    let out = urzua(&dir, &["hooks", "install"]);
    assert!(out.status.success(), "{out:?}");
    plant(&dir);
    let hook = dir.join(".git/hooks/pre-commit");
    let text = std::fs::read_to_string(&hook).unwrap();
    std::fs::write(
        &hook,
        text.replacen('\n', "\necho 'pre-commit: another tool' >&2\n", 1),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let report = check(&dir, &["--base", "HEAD"]);
    let out = common::urzua()
        .args(["hooks", "verify", "pre-commit", "--run"])
        .env("URZUA_BIN", env!("CARGO_BIN_EXE_urzua"))
        .current_dir(&dir)
        .output()
        .unwrap();
    let verify: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        verify["hooks"][0]["urzua_output"],
        serde_json::json!([report]),
        "{verify}"
    );
}
