//! A git hook that cannot get a verdict from urzua blocks (`ADR-107`,
//! `MILE-368`): it exits 2 and prints the `not-run` report alone; a blocking
//! finding exits 1 with urzua's report alone; a clean run exits 0. Nothing in
//! the configuration turns it off.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Output;

const CONFIG: &str = "schema_version: 2\nrules: {header.required-fields: error}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [Status]\n";
const WITHOUT_URZUA: &str = "/usr/bin:/bin";

fn fixture(name: &str, extra: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-hooks-not-run-{name}"));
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

fn install(dir: &Path) -> serde_json::Value {
    let out = common::urzua()
        .args(["hooks", "install"])
        .current_dir(dir)
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).unwrap()
}

fn break_a_record(dir: &Path) {
    std::fs::write(
        dir.join("docs/adr/ADR-2-b.md"),
        "---\nDate: 2026-01-01\n---\n# B\n",
    )
    .unwrap();
    common::git(dir, &["add", "-A"]);
}

fn script(dir: &Path, name: &str, body: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// `sh -c <cmd>` in `dir`, with only `env` added to a clean environment.
fn sh(dir: &Path, cmd: &str, env: &[(&str, &str)]) -> Output {
    let mut c = std::process::Command::new("/bin/sh");
    c.args(["-c", cmd])
        .current_dir(dir)
        .env_clear()
        .env("PATH", WITHOUT_URZUA)
        .env("HOME", dir);
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn urzua_bin() -> &'static str {
    env!("CARGO_BIN_EXE_urzua")
}

fn system_urzua() -> bool {
    Path::new("/usr/bin/urzua").exists() || Path::new("/bin/urzua").exists()
}

/// Everything the run printed, which must be one JSON object and nothing else.
fn only_report(out: &Output) -> serde_json::Value {
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let trimmed = text.trim();
    assert_eq!(trimmed.lines().count(), 1, "one line, nothing else: {text}");
    serde_json::from_str(trimmed).unwrap_or_else(|e| panic!("not one JSON object ({e}): {text}"))
}

/// Exit 2 with the `not-run` report and nothing else; its `error`.
fn assert_not_run(out: &Output, what: &str) -> String {
    assert_eq!(out.status.code(), Some(2), "{what}: {out:?}");
    let r = only_report(out);
    assert_eq!(r["status"], "not-run", "{what}: {r}");
    assert_eq!(r["schema_version"], 1, "{what}: {r}");
    assert!(
        r["error"].as_str().is_some_and(|e| !e.is_empty()),
        "{what}: {r}"
    );
    assert!(
        r["error_kinds"].as_array().is_some_and(|k| k.len() == 1),
        "{what}: {r}"
    );
    for key in ["next_action", "next_action_reason", "next_action_argv"] {
        assert!(r[key].is_null(), "{what}: {key}: {r}");
    }
    assert_eq!(
        r["next_action_inputs"],
        serde_json::json!([]),
        "{what}: {r}"
    );
    r["error"].as_str().unwrap().to_string()
}

/// The one-line form `install` offers for a hook it will not write.
fn shell_line(hook: &str) -> String {
    let dir = fixture("line", "");
    let elsewhere = common::TempDir::new("urzua-hooks-not-run-elsewhere");
    common::git(
        &dir,
        &["config", "core.hooksPath", elsewhere.to_str().unwrap()],
    );
    let report = install(&dir);
    let marker = " to run urzua from it: ";
    report["problems"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p.as_str())
        .filter(|p| p.contains(&format!("hooks run {hook} ")))
        .find_map(|p| p.split_once(marker).map(|(_, line)| line.to_string()))
        .expect("the line")
}

/// The framework stanza's `entry` for `hook`, as the shell command it is.
fn framework_entry(hook: &str) -> String {
    let dir = fixture("framework", "");
    std::fs::write(dir.join(".pre-commit-config.yaml"), "repos:\n").unwrap();
    let report = install(&dir);
    let stanza = report["stanza"].as_str().unwrap().to_string();
    let at = stanza.find(&format!("id: urzua-{hook}")).unwrap();
    let line = stanza[at..]
        .lines()
        .find_map(|l| l.trim().strip_prefix("entry: "))
        .unwrap();
    let inner = line.strip_prefix('\'').unwrap().strip_suffix('\'').unwrap();
    inner.replace("''", "'")
}

#[test]
fn every_installed_hook_form_without_the_binary_prints_only_the_not_run_literal_and_exits_2() {
    if system_urzua() {
        eprintln!("SKIPPED: urzua is installed system-wide");
        return;
    }
    let dir = fixture("absent", "");
    install(&dir);
    for hook in ["pre-commit", "pre-push"] {
        let path = dir.join(".git/hooks").join(hook);
        let block = sh(&dir, &format!("sh {}", path.display()), &[]);
        let error = assert_not_run(&block, &format!("the {hook} block"));
        assert!(error.contains("not installed"), "{error}");
        let line = sh(&dir, &shell_line(hook), &[]);
        assert_not_run(&line, &format!("the {hook} line"));
        let entry = sh(&dir, &framework_entry(hook), &[]);
        assert_not_run(&entry, &format!("the {hook} framework entry"));
        let not_executable = sh(
            &dir,
            &format!("sh {}", path.display()),
            &[("URZUA_BIN", "/nonexistent/urzua")],
        );
        assert_not_run(
            &not_executable,
            &format!("the {hook} block, URZUA_BIN missing"),
        );
    }

    break_a_record(&dir);
    let out = common::isolated_git()
        .args(["commit", "-q", "-m", "x"])
        .env_remove("URZUA_BIN")
        .env("PATH", WITHOUT_URZUA)
        .current_dir(&dir)
        .output()
        .unwrap();
    // git reports any failed hook as its own exit 1; the hook's 2 is above.
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(only_report(&out)["status"], "not-run", "{out:?}");
}

#[test]
fn hooks_run_without_the_check_binary_is_a_not_run_report_alone() {
    let dir = fixture("run-absent", "");
    let out = common::urzua()
        .args(["hooks", "run", "pre-commit"])
        .env("URZUA_HOOKS_CHECK_FOR_TESTS", dir.join("no-such-urzua"))
        .current_dir(&dir)
        .output()
        .unwrap();
    let error = assert_not_run(&out, "hooks run, binary gone");
    assert!(error.contains("could not start"), "{error}");
}

#[test]
fn a_check_that_cannot_run_or_dies_without_a_report_exits_2_with_the_not_run_report_alone() {
    let dir = fixture(
        "check-2",
        "hooks:\n  pre-commit: [check, --rules, no.such-rule]\n  pre-push: [check, --rules, no.such-rule]\n",
    );
    install(&dir);
    for hook in ["pre-commit", "pre-push"] {
        let direct = common::urzua()
            .args(["hooks", "run", hook])
            .current_dir(&dir)
            .output()
            .unwrap();
        let error = assert_not_run(&direct, &format!("hooks run {hook}, check exits 2"));
        assert!(
            error.contains("no.such-rule"),
            "urzua's own report: {error}"
        );
        let through = sh(
            &dir,
            &format!("sh .git/hooks/{hook}"),
            &[("URZUA_BIN", urzua_bin())],
        );
        let error = assert_not_run(&through, &format!("the {hook} block, check exits 2"));
        assert!(
            error.contains("no.such-rule"),
            "urzua's own report: {error}"
        );
    }

    let dir = fixture("check-3", "");
    install(&dir);
    let dies = script(&dir, "dies.sh", "echo 'half a line' >&2; exit 3");
    let dies = dies.to_str().unwrap();
    let direct = common::urzua()
        .args(["hooks", "run", "pre-commit"])
        .env("URZUA_HOOKS_CHECK_FOR_TESTS", dies)
        .current_dir(&dir)
        .output()
        .unwrap();
    let error = assert_not_run(&direct, "hooks run, check exits 3");
    assert!(error.contains("exited 3 without a report"), "{error}");
    let through = sh(
        &dir,
        "sh .git/hooks/pre-commit",
        &[
            ("URZUA_BIN", urzua_bin()),
            ("URZUA_HOOKS_CHECK_FOR_TESTS", dies),
        ],
    );
    let error = assert_not_run(&through, "the block, check exits 3");
    assert!(error.contains("exited 3 without a report"), "{error}");

    // `hooks run` itself ending without a report: an older release's usage
    // error (exit 2 and prose) or any other status.
    for (name, body) in [
        (
            "old.sh",
            "echo 'error: unrecognized subcommand' >&2; exit 2",
        ),
        ("other.sh", "echo 'killed' >&2; exit 3"),
    ] {
        let fake = script(&dir, name, body);
        let out = sh(
            &dir,
            "sh .git/hooks/pre-commit",
            &[("URZUA_BIN", fake.to_str().unwrap())],
        );
        let error = assert_not_run(&out, name);
        assert!(error.contains("urzua hooks run exited"), "{error}");
    }
}

#[test]
fn a_blocking_hook_prints_urzuas_report_alone_and_a_clean_one_nothing() {
    let dir = fixture("blocking", "");
    install(&dir);
    for hook in ["pre-commit", "pre-push"] {
        let clean = sh(
            &dir,
            &format!("sh .git/hooks/{hook}"),
            &[("URZUA_BIN", urzua_bin())],
        );
        assert_eq!(clean.status.code(), Some(0), "{hook}: {clean:?}");
        assert!(
            clean.stdout.is_empty() && clean.stderr.is_empty(),
            "{hook}: {clean:?}"
        );
    }
    break_a_record(&dir);
    for hook in ["pre-commit", "pre-push"] {
        let direct = common::urzua()
            .args(["hooks", "run", hook])
            .current_dir(&dir)
            .output()
            .unwrap();
        let through = sh(
            &dir,
            &format!("sh .git/hooks/{hook}"),
            &[("URZUA_BIN", urzua_bin())],
        );
        for (what, out) in [("hooks run", &direct), ("the block", &through)] {
            assert_eq!(out.status.code(), Some(1), "{hook} {what}: {out:?}");
            let r = only_report(out);
            assert_ne!(r["status"], "not-run", "{hook} {what}: {r}");
            assert!(
                r["findings"].to_string().contains("header.required-fields"),
                "{hook} {what}: {r}"
            );
        }
    }

    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!("{CONFIG}hooks:\n  print_success: true\n"),
    )
    .unwrap();
    std::fs::write(
        dir.join("docs/adr/ADR-2-b.md"),
        "---\nStatus: Draft\n---\n# B\n",
    )
    .unwrap();
    common::git(&dir, &["add", "-A"]);
    let out = common::urzua()
        .args(["hooks", "run", "pre-commit"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let r = only_report(&out);
    assert!(
        r.get("findings").is_some(),
        "print_success prints the report: {r}"
    );
}

#[test]
fn a_configuration_naming_hooks_on_not_run_is_refused_like_any_unknown_key() {
    let dir = fixture("on-not-run", "");
    install(&dir);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!("{CONFIG}hooks:\n  on_not_run: warn\n"),
    )
    .unwrap();
    let check = common::urzua()
        .arg("check")
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(2), "{check:?}");
    let r: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(r["error_kinds"], serde_json::json!(["config"]), "{r}");
    assert!(
        r["error"]
            .as_str()
            .unwrap()
            .contains("unknown field `on_not_run`"),
        "{r}"
    );
    let through = sh(
        &dir,
        "sh .git/hooks/pre-commit",
        &[("URZUA_BIN", urzua_bin())],
    );
    let error = assert_not_run(&through, "the block, on_not_run named");
    assert!(error.contains("unknown field `on_not_run`"), "{error}");
}
