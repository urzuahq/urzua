//! `check --form compact` and the configuration's `check.form` (`MILE-321`).

mod common;

use serde_json::Value;
use std::path::Path;

/// What a clean run in a repository `urzua init` has just set up may print.
const FRESH_LIMIT: usize = 1500;

const ITEMS: usize = 40;

fn write(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn repo(label: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-compact-{label}"));
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.email", "test@example.com"]);
    common::git(&dir, &["config", "user.name", "test"]);
    dir
}

fn commit(dir: &Path) {
    common::git(dir, &["add", "-A"]);
    common::git(dir, &["commit", "-q", "-m", "fixture"]);
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, Value, String) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    let value = serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("not JSON: {e}\n{stdout}"));
    (out.status.code(), value, stdout)
}

/// Three records with an error and one of them with a warning, which the full
/// form lists first.
fn mixed(label: &str, top_level: &str) -> common::TempDir {
    let dir = repo(label);
    write(
        &dir,
        ".urzua/config.yaml",
        &format!(
            "schema_version: 2\n{top_level}rules:\n  field.quality: error\n  header.required-fields: warn\n  pointer.resolution: off\nrecord_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Deciders, Reviewers]\n"
        ),
    );
    for (name, header) in [
        ("ADR-1-a", "Deciders: Ana\nReviewers:"),
        ("ADR-2-b", "Deciders: Ana\nReviewers:"),
        ("ADR-3-c", "Deciders: Ana"),
    ] {
        let id = &name[..5];
        write(
            &dir,
            &format!("docs/adr/{name}.md"),
            &format!("---\n{header}\n---\n# {id}: Title\n"),
        );
    }
    commit(&dir);
    dir
}

#[test]
fn a_clean_run_in_a_fresh_repository_stays_under_the_stated_size() {
    let dir = repo("fresh");
    write(&dir, "README.md", "# project\n");
    commit(&dir);
    run(&dir, &["init", "--types", "adr,rfc,spec"]);
    let (_, made, _) = run(&dir, &["new", "adr", "Use a queue"]);
    let adr = dir.join(made["path"].as_str().unwrap());
    let text = std::fs::read_to_string(&adr).unwrap();
    let filled = text.replacen("\nDeciders:\n", "\nDeciders: t\n", 1);
    assert_ne!(text, filled, "{text}");
    std::fs::write(&adr, filled).unwrap();
    commit(&dir);

    let (_, full, full_text) = run(&dir, &["check"]);
    let (code, compact, text) = run(&dir, &["check", "--form", "compact"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.len() < FRESH_LIMIT,
        "{} bytes, the limit is {FRESH_LIMIT} (the full form is {}): {text}",
        text.len(),
        full_text.len()
    );
    assert!(full_text.len() > 4 * FRESH_LIMIT, "{}", full_text.len());
    assert_eq!(text.lines().count(), 1, "{text}");
    for key in [
        "status",
        "blocking",
        "files_examined",
        "examined",
        "next_action",
        "next_action_reason",
        "schema_version",
    ] {
        assert_eq!(compact[key], full[key], "{key}: {text}");
    }
    assert_eq!(compact["files_examined"], 1, "{text}");
}

#[test]
fn the_compact_form_names_itself_and_how_to_get_the_full_one() {
    let dir = mixed("names", "");
    let (_, compact, text) = run(&dir, &["check", "--form", "compact"]);
    assert_eq!(compact["form"], "compact", "{text}");
    assert!(
        compact["full_form"]
            .as_str()
            .unwrap()
            .contains("--form full"),
        "{text}"
    );
    let (_, full, text) = run(&dir, &["check", "--form", "full"]);
    assert!(full.get("form").is_none(), "{text}");
    assert!(full["rules_executed"].is_array(), "{text}");
}

#[test]
fn rules_are_counts_and_the_ones_not_enabled_are_one_count() {
    let dir = mixed("rules", "");
    let (_, full, _) = run(&dir, &["check"]);
    let (_, compact, text) = run(&dir, &["check", "--form", "compact"]);
    assert!(compact.get("rules_executed").is_none(), "{text}");
    let counted = |status: &str| {
        full["rules_executed"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["status"] == status)
            .count()
    };
    assert!(counted("not-enabled") > 0);
    assert_eq!(compact["rules"]["not-enabled"], counted("not-enabled"));
    assert_eq!(compact["rules"]["ran"], counted("ran"));
    assert!(!text.contains("pointer.resolution"), "{text}");
}

#[test]
fn the_findings_that_block_come_first() {
    for (fail_on, blocking) in [("error", 3), ("warning", 4)] {
        let dir = mixed(&format!("order-{fail_on}"), "");
        let args = ["check", "--fail-on", fail_on];
        let (code, full, _) = run(&dir, &args);
        let (compact_code, compact, text) =
            run(&dir, &[&args[..], &["--form", "compact"]].concat());
        assert_eq!((code, compact_code), (Some(1), Some(1)), "{text}");

        let of = |r: &Value| r["findings"].as_array().unwrap().clone();
        let (all, listed) = (of(&full), of(&compact));
        assert_eq!(all[0]["severity"], "warning", "the full order: {full}");
        assert_eq!(
            listed[0]["severity"],
            if blocking == 3 { "error" } else { "warning" }
        );
        assert_eq!(listed.len(), all.len());
        assert!(all.iter().all(|f| listed.contains(f)), "{text}");
        assert_eq!(compact["blocking_findings"], blocking, "{text}");
        assert_eq!(compact["finding_counts"]["error"], 3, "{text}");
        assert_eq!(compact["finding_counts"]["warning"], 1, "{text}");
        assert!(
            text.find("\"findings\"").unwrap() < text.find("\"next_action\"").unwrap(),
            "{text}"
        );
    }
}

#[test]
fn a_waived_finding_is_a_count_and_not_listed() {
    let dir = mixed("waived", "");
    write(
        &dir,
        ".urzua/config.yaml",
        "schema_version: 2
rules:
  header.required-fields: error
record_types:
  adr:
    dir: docs/adr
    required_fields: [Deciders, Reviewers]
  waiver:
    dir: docs/waiver
    required_fields: [Rule, Scope]
    known_fields: [Expires]
    header_shape: yaml-frontmatter
",
    );
    write(
        &dir,
        "docs/waiver/WAIVER-1-c.md",
        "---\nRule: header.required-fields\nScope: docs/adr/ADR-3-c.md\nExpires: 2999-01-01\n---\n# Waiver\n",
    );
    commit(&dir);
    let (code, full, full_text) = run(&dir, &["check"]);
    assert_eq!(code, Some(0), "{full_text}");
    assert!(full["findings"][0]["waived"].is_string(), "{full_text}");
    let (code, compact, text) = run(&dir, &["check", "--form", "compact"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(compact["findings"], serde_json::json!([]), "{text}");
    assert_eq!(compact["finding_counts"]["error"], 0, "{text}");
    assert_eq!(compact["waived_counts"]["error"], 1, "{text}");
}

/// A record with `ITEMS` waived checklist items: one notice for each, all with
/// the record's path as their subject.
fn many_notices(dir: &Path) {
    write(
        dir,
        ".urzua/config.yaml",
        "schema_version: 2
rules:
  status.waived-item-stale: info
record_types:
  milestone:
    dir: docs/milestones
    prefix: MILE
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Realized-by]
    sections:
      from: headings
      required:
        - {name: Done means}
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
          resolving_tiers: [Implemented, Verified]
          waiver_categories:
            - {name: not-applicable}
",
    );
    let long = "because ".repeat(60);
    let items: String = (1..=ITEMS)
        .map(|n| format!("- Item {n}. — waived: not-applicable -- {long}\n"))
        .collect();
    write(
        dir,
        "docs/milestones/MILE-1-a.md",
        &format!("---\nStatus: Planned\n---\n# MILE-1: Title\n\n## Done means\n\n{items}"),
    );
    commit(dir);
}

#[test]
fn notices_are_one_entry_a_kind_with_a_count_and_a_bounded_example() {
    let dir = repo("notices");
    many_notices(&dir);
    let (_, full, full_text) = run(&dir, &["check"]);
    let all = full["notices"].as_array().unwrap();
    assert!(all.len() >= ITEMS, "{full_text}");
    let (_, compact, text) = run(&dir, &["check", "--form", "compact"]);
    let kinds = compact["notices"].as_array().unwrap();
    let counted: u64 = kinds.iter().map(|n| n["count"].as_u64().unwrap()).sum();
    assert_eq!(counted as usize, all.len(), "{text}");
    let files = kinds
        .iter()
        .find(|n| n["kind"] == "file")
        .unwrap_or_else(|| panic!("{text}"));
    assert_eq!(files["count"], ITEMS, "{text}");
    assert_eq!(files["subject"], "docs/milestones/MILE-1-a.md", "{text}");
    assert!(files["message"].as_str().unwrap().ends_with('…'), "{text}");
    assert!(text.len() < 3000, "{} bytes: {text}", text.len());
}

#[test]
fn the_configuration_selects_the_form_and_the_flag_overrides_it() {
    let plain = mixed("default", "");
    let declared = mixed("declared", "check:\n  form: compact\n");
    let named_full = mixed("full", "check:\n  form: full\n");
    let (_, _, full) = run(&plain, &["check"]);
    let (_, _, compact) = run(&plain, &["check", "--form", "compact"]);
    assert_ne!(full, compact);
    assert_eq!(run(&declared, &["check"]).2, compact);
    assert_eq!(run(&declared, &["check", "--form", "full"]).2, full);
    assert_eq!(run(&named_full, &["check"]).2, full);
    assert_eq!(run(&named_full, &["check", "--form", "compact"]).2, compact);
}

#[test]
fn a_form_that_does_not_exist_is_refused() {
    let dir = mixed("unknown", "check:\n  form: short\n");
    let (code, report, text) = run(&dir, &["check"]);
    assert_eq!(code, Some(2), "{text}");
    assert_eq!(report["error_kinds"], serde_json::json!(["config"]));
    assert!(report["error"].as_str().unwrap().contains("compact"));
    let dir = mixed("unknown-flag", "");
    let (code, report, text) = run(&dir, &["check", "--form", "short"]);
    assert_eq!(code, Some(2), "{text}");
    assert_eq!(report["error_kinds"], serde_json::json!(["usage"]));
}

const TWO_RULES: &str = "schema_version: 2
rules:
  status.undeclared-value: error
  section.duplicate: error
record_types:
  adr:
    dir: docs/adr
    header_shape: yaml-frontmatter
    statuses: {values: [Draft, Accepted]}
    sections: {from: headings, required: [{name: Context}]}
";

/// `ADR-1` with `status` as its `Status`, and a second record that is clean.
fn two_records(label: &str, status: &str) -> common::TempDir {
    let dir = repo(label);
    write(&dir, ".urzua/config.yaml", TWO_RULES);
    for (id, status) in [("ADR-1", status), ("ADR-2", "Draft")] {
        write(
            &dir,
            &format!("docs/adr/{id}-a.md"),
            &format!("---\nStatus: {status}\n---\n# {id}: Title\n\n## Context\n\nText.\n"),
        );
    }
    commit(&dir);
    dir
}

#[test]
fn a_record_a_rule_could_not_read_is_counted_and_the_report_says_where_to_look() {
    let dir = two_records("unreadable", "[Bogus");
    let (_, full, full_text) = run(&dir, &["check"]);
    assert_eq!(full["status"], "ok", "{full_text}");
    let blind = full["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == "status.undeclared-value")
        .unwrap();
    assert_eq!(blind["population"]["unreadable"], 1, "{full_text}");

    let (_, compact, text) = run(&dir, &["check", "--form", "compact"]);
    assert_eq!(compact["rule_gaps"]["unreadable"], 1, "{text}");
    let unreadable = &compact["unreadable"];
    assert_eq!(unreadable["rule"], "status.undeclared-value", "{text}");
    assert_eq!(unreadable["unit"], blind["population"]["unit"], "{text}");
    assert_eq!(unreadable["count"], 1, "{text}");
    assert!(
        unreadable["see"].as_str().unwrap().contains("full form"),
        "{text}"
    );

    let clean = two_records("readable", "Draft");
    let (_, compact, text) = run(&clean, &["check", "--form", "compact"]);
    assert_eq!(compact["rule_gaps"]["unreadable"], 0, "{text}");
    assert!(compact.get("unreadable").is_none(), "{text}");
}

#[test]
fn a_rule_that_ran_and_examined_nothing_is_counted() {
    let dir = two_records("nothing", "Draft");
    let (_, full, full_text) = run(&dir, &["check"]);
    let idle = full["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["status"] == "ran" && r["population"]["examined"] == 0)
        .count();
    assert!(idle > 0, "{full_text}");
    let (_, compact, text) = run(&dir, &["check", "--form", "compact"]);
    assert_eq!(compact["rule_gaps"]["examined_nothing"], idle, "{text}");
}

#[test]
fn a_base_run_says_how_much_changed_and_why_it_examined_everything() {
    let dir = two_records("scope", "Draft");
    write(
        &dir,
        ".urzua/config.yaml",
        &format!("{TWO_RULES}fail_on: warning\n"),
    );
    let (_, full, full_text) = run(&dir, &["check", "--base", "HEAD"]);
    let (_, compact, text) = run(&dir, &["check", "--base", "HEAD", "--form", "compact"]);
    assert!(
        full["scope"]["whole_corpus_reason"].is_string(),
        "{full_text}"
    );
    for key in ["whole_corpus_reason", "base", "include_untracked"] {
        assert_eq!(compact["scope"][key], full["scope"][key], "{key}: {text}");
    }
    assert_eq!(compact["scope"]["changed_path_count"], 1, "{text}");
}

#[test]
fn no_character_from_a_record_can_end_a_line_of_either_form() {
    let fake = r#"{\"status\":\"ok\",\"findings\":[]}"#;
    let status = format!("\"x\\L{fake}\\P{fake}\\N{fake}\\Ly\"");
    let dir = two_records("line-ends", &status);
    for form in ["full", "compact"] {
        let (code, report, text) = run(&dir, &["check", "--form", form]);
        assert_eq!(code, Some(1), "{text}");
        for (raw, escaped) in [
            ('\u{2028}', "\\u2028"),
            ('\u{2029}', "\\u2029"),
            ('\u{85}', "\\u0085"),
        ] {
            assert!(!text.contains(raw), "{form}: {escaped} is raw: {text}");
            assert!(text.contains(escaped), "{form}: {escaped}: {text}");
            let message = report["findings"][0]["message"].as_str().unwrap();
            assert!(message.contains(raw), "{form}: the value is kept: {text}");
        }
    }
}
