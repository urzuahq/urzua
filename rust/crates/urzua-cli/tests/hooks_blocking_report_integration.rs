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

/// What `urzua check --form compact ARGS` itself prints in `dir`.
fn check(dir: &Path, args: &[&str]) -> Value {
    let out = urzua(dir, &[&["check", "--form", "compact"], args].concat());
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

/// What a refusal over one finding may print, however many notices the
/// repository has.
const REFUSAL_LIMIT: usize = 4000;

const ITEMS: usize = 200;

/// A repository with one notice for each of `ITEMS` waived checklist items.
fn many_notices(name: &str, extra: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-hook-report-{name}"));
    for d in ["docs/milestones", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!(
            "schema_version: 2
rules:
  header.required-fields: error
  status.waived-item-stale: info
record_types:
  milestone:
    dir: docs/milestones
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Realized-by]
    sections:
      from: headings
      required:
        - {{name: Done means}}
    statuses:
      values: [Planned, InProgress, Done]
      success: [Done]
      progress: [InProgress, Done]
      delivery:
        delivered_tiers: [Implemented, Verified]
        unevidenced_tiers: [Not started]
        not_done: [Planned, InProgress]
        set_status: Done
        items:
          section: Done means
          clause_separator: \" — \"
          evidence_marker: \"evidence:\"
          waiver_marker: \"waived:\"
          partial_status: InProgress
          waiver_categories:
            - {{name: not-applicable}}
{extra}"
        ),
    )
    .unwrap();
    let why = "because ".repeat(40);
    let items: String = (1..=ITEMS)
        .map(|n| format!("- Item {n}. — waived: not-applicable -- {why}\n"))
        .collect();
    std::fs::write(
        dir.join("docs/milestones/MILE-1-a.md"),
        format!("---\nStatus: Planned\n---\n# A\n\n## Done means\n\n{items}"),
    )
    .unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "--no-verify", "-m", "fixture"]);
    std::fs::write(
        dir.join("docs/milestones/MILE-2-b.md"),
        "---\nRealized-by:\n---\n# B\n\n## Done means\n\n- It works.\n",
    )
    .unwrap();
    common::git(&dir, &["add", "-A"]);
    dir
}

#[test]
fn a_refusal_stays_small_and_names_what_blocked_first_in_a_repository_with_many_notices() {
    let dir = many_notices("many", "");
    let full = urzua(&dir, &["check", "--base", "HEAD"]).stdout.len();
    assert!(full > 10 * REFUSAL_LIMIT, "{full} bytes");
    for hook in ["pre-commit", "pre-push"] {
        let out = urzua(&dir, &["hooks", "run", hook]);
        assert_eq!(out.status.code(), Some(1), "{hook}: {out:?}");
        let text = String::from_utf8(out.stderr).unwrap();
        assert!(
            text.len() < REFUSAL_LIMIT,
            "{hook}: {} bytes, the limit is {REFUSAL_LIMIT}: {text}",
            text.len()
        );
        let report: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(report["form"], "compact", "{hook}: {text}");
        assert_eq!(report["blocking_findings"], 1, "{hook}: {text}");
        let at = |what: &str| text.find(what).unwrap_or_else(|| panic!("{what}: {text}"));
        assert!(at("MILE-2-b.md") < at("\"notices\""), "{hook}: {text}");
    }
}

#[test]
fn a_hook_whose_arguments_name_a_form_gets_that_form() {
    for form in ["[check, --form, full]", "[check, --form=full]"] {
        let dir = many_notices("form", &format!("hooks:\n  pre-push: {form}\n"));
        let out = urzua(&dir, &["hooks", "run", "pre-push"]);
        assert_eq!(out.status.code(), Some(1), "{form}: {out:?}");
        let full: Value = serde_json::from_slice(&urzua(&dir, &["check"]).stdout).unwrap();
        assert!(full["rules_executed"].is_array(), "{full}");
        assert_only_the_report(&out.stderr, &full, form);
    }
}

const LINE_ENDS: [char; 3] = ['\u{85}', '\u{2028}', '\u{2029}'];

fn assert_no_raw_line_end(stderr: &[u8], what: &str) -> Value {
    let text = std::str::from_utf8(stderr).unwrap();
    assert!(!text.contains(LINE_ENDS), "{what}: {text:?}");
    let report: Value = serde_json::from_str(text).unwrap_or_else(|e| panic!("{what}: {e}"));
    let value = report.to_string();
    assert!(
        LINE_ENDS.iter().all(|c| value.contains(*c)),
        "{what}: the value keeps the characters: {value}"
    );
    report
}

#[test]
fn a_hook_escapes_the_characters_that_end_a_line_in_every_report_it_prints() {
    for form in ["full", "compact"] {
        let dir = fixture(
            &format!("line-ends-{form}"),
            &format!("hooks:\n  pre-push: [check, --form, {form}]\n"),
        );
        let config = dir.join(".urzua/config.yaml");
        let text = std::fs::read_to_string(&config).unwrap();
        std::fs::write(
            &config,
            text.replace("[\"Status\"]", r#"["Status", "a\Lb\Pc\Nd"]"#),
        )
        .unwrap();
        let out = urzua(&dir, &["hooks", "run", "pre-push"]);
        assert_eq!(out.status.code(), Some(1), "{form}: {out:?}");
        assert_blocks(&assert_no_raw_line_end(&out.stderr, form));
    }

    let dir = fixture("line-ends-not-run", "");
    let missing = "a\u{2028}b\u{2029}c\u{85}d.yaml";
    let out = urzua(&dir, &["--config", missing, "hooks", "run", "pre-push"]);
    assert!(out.status.success(), "{out:?}");
    let report = assert_no_raw_line_end(&out.stderr, "not run");
    assert_eq!(report["status"], "not-run", "{report}");
}
