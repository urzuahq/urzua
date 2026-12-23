//! A milestone delivered and later superseded by a decision (`MILE-422`): the
//! type declares a terminal status under `statuses.delivery.items.superseded`,
//! and a record reaches it only while every Done-means item is waived with the
//! declared category. `check` reports a `success` status whose items all say so
//! and `fix --apply` writes the status; the same status on any other record, and
//! the same move from a status that is not finished, are refused. Every test runs
//! the real binary over a fixture corpus.
//!
//! Verifies: MILE-422

mod common;

use std::path::Path;

const SUPERSEDED: &str = "          superseded:
            status: Superseded
            waiver_category: superseded-by-decision
";

fn config(superseded: &str, transitions: &str) -> String {
    format!(
        "schema_version: 2
rules:
  status.delivery-agreement: error
  status.done-items-shape: error
  status.transition-allowed: error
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
        - {{name: Done means}}
    statuses:
      values: [Planned, InProgress, Done, WontDo, Superseded]
      success: [Done, Superseded]
      failure: [WontDo]
      progress: [InProgress, Done]
      initial: [Planned, Done]
{transitions}      delivery:
        delivered_tiers: [Implemented, Verified]
        unevidenced_tiers: [\"Not started\"]
        not_done: [Planned, InProgress]
        set_status: Done
        items:
          section: \"Done means\"
          clause_separator: \" — \"
          evidence_marker: \"evidence:\"
          waiver_marker: \"waived:\"
          partial_status: \"InProgress\"
          resolving_tiers: [Specified, Implemented, Verified]
          waiver_categories:
            - {{name: not-applicable}}
            - {{name: superseded-by-decision, cite: required}}
{superseded}"
    )
}

const TRANSITIONS: &str = "      transitions:
        Planned: [InProgress, Done, WontDo]
        InProgress: [Planned, Done, WontDo]
        Done: [Planned, InProgress, Superseded]
        WontDo: []
        Superseded: [InProgress]
";

fn declared() -> String {
    config(SUPERSEDED, TRANSITIONS)
}

fn milestone(status: &str, done_means: &str) -> String {
    format!(
        "---\nStatus: {status}\n---\n# X\n\n## Done means\n\n{done_means}\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Filed. | **structural** |\n"
    )
}

fn repo(name: &str, config: &str, status: &str, done_means: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-superseded-{name}"));
    for d in ["docs/milestones", "src", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    write(&dir, status, done_means);
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["add", "-A"]);
    dir
}

fn write(dir: &Path, status: &str, done_means: &str) {
    std::fs::write(
        dir.join("docs/milestones/MILE-1-m.md"),
        milestone(status, done_means),
    )
    .unwrap();
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn parsed(out: &std::process::Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "json: {e}\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn findings<'a>(report: &'a serde_json::Value, rule: &str) -> Vec<&'a serde_json::Value> {
    report["findings"]
        .as_array()
        .map(|a| a.iter().filter(|f| f["rule"] == rule).collect())
        .unwrap_or_default()
}

fn message(finding: &serde_json::Value) -> &str {
    finding["message"].as_str().unwrap()
}

const SUPERSEDED_ITEMS: &str = "- The audit command runs. — waived: superseded-by-decision (ADR-79) -- the command was removed
- The audit report is written. — evidence: code:src/gone.rs — waived: superseded-by-decision (ADR-79) -- the report went with the command
";

const MIXED_ITEMS: &str =
    "- The audit command runs. — waived: superseded-by-decision (ADR-79) -- the command was removed
- The audit report is written. — waived: not-applicable -- never needed
";

const UNMET_ITEMS: &str =
    "- The audit command runs. — waived: superseded-by-decision (ADR-79) -- the command was removed
- The audit report is written.
";

const RESOLVED_ITEMS: &str =
    "- The audit command runs. — waived: superseded-by-decision (ADR-79) -- the command was removed
- The code exists. — evidence: code:src/a.rs
";

#[test]
fn a_done_milestone_whose_every_item_a_decision_superseded_is_repaired_to_superseded() {
    let dir = repo("repair", &declared(), "Done", SUPERSEDED_ITEMS);
    let report = parsed(&run(&dir, &["check"]));
    let found = findings(&report, "status.delivery-agreement");
    assert_eq!(found.len(), 1, "{report}");
    assert!(
        message(found[0]).contains("set Status to 'Superseded'"),
        "{report}"
    );
    let action = &found[0]["suggested_action"];
    assert_eq!(action["kind"], "run-command", "{report}");
    let argv: Vec<&str> = action["target"]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    assert_eq!(argv[0], "urzua");
    common::git(&dir, &["config", "user.name", "tester"]);
    common::git(&dir, &["config", "user.email", "t@example.com"]);
    let out = run(&dir, &argv[1..]);
    assert!(out.status.success(), "{argv:?} {out:?}");
    let text = std::fs::read_to_string(dir.join("docs/milestones/MILE-1-m.md")).unwrap();
    assert!(text.contains("Status: Superseded"), "{text}");
    let again = run(&dir, &["check"]);
    let report = parsed(&again);
    assert!(
        findings(&report, "status.delivery-agreement").is_empty(),
        "{report}"
    );
    assert!(again.status.success(), "{report}");
}

#[test]
fn a_milestone_with_an_unmet_item_or_another_waiver_is_not_moved_to_superseded() {
    for (name, items) in [("mixed", MIXED_ITEMS), ("unmet", UNMET_ITEMS)] {
        let dir = repo(name, &declared(), "Done", items);
        let before = std::fs::read_to_string(dir.join("docs/milestones/MILE-1-m.md")).unwrap();
        let report = parsed(&run(&dir, &["check"]));
        let found = findings(&report, "status.delivery-agreement");
        assert!(
            found.iter().all(|f| !message(f).contains("'Superseded'")),
            "{name}: {report}"
        );
        // Nothing is pending, so `--ids` would name no repair; apply all.
        let out = run(&dir, &["fix", "--apply", "--by", "tester"]);
        let after = std::fs::read_to_string(dir.join("docs/milestones/MILE-1-m.md")).unwrap();
        assert_eq!(after, before, "{name}: fix wrote a status\n{out:?}");
    }
}

#[test]
fn the_superseded_status_on_a_milestone_whose_items_do_not_say_so_is_an_error() {
    for (name, items, cause) in [
        ("mixed", MIXED_ITEMS, "it is waived `not-applicable`"),
        ("unmet", UNMET_ITEMS, "it carries no waiver"),
        ("resolved", RESOLVED_ITEMS, "it resolves"),
    ] {
        let dir = repo(name, &declared(), "Superseded", items);
        let out = run(&dir, &["check"]);
        let report = parsed(&out);
        let found = findings(&report, "status.delivery-agreement");
        assert_eq!(found.len(), 1, "{name}: {report}");
        assert!(message(found[0]).contains(cause), "{name}: {report}");
        assert!(!out.status.success(), "{name}: {report}");
    }
}

#[test]
fn the_superseded_status_on_a_milestone_with_no_items_is_an_error() {
    let dir = repo("empty", &declared(), "Superseded", "No list here.\n");
    let report = parsed(&run(&dir, &["check"]));
    let found = findings(&report, "status.delivery-agreement");
    assert!(
        found
            .iter()
            .any(|f| message(f).contains("the section has no items")),
        "{report}"
    );
}

#[test]
fn a_milestone_may_reach_superseded_only_from_done() {
    for (from, allowed) in [("Done", true), ("Planned", false), ("InProgress", false)] {
        let items = if from == "Done" {
            SUPERSEDED_ITEMS
        } else {
            MIXED_ITEMS
        };
        let dir = repo(&format!("edge-{from}"), &declared(), from, items);
        common::commit_all(&dir, 1);
        write(&dir, "Superseded", SUPERSEDED_ITEMS);
        let report = parsed(&run(&dir, &["check", "--base", "HEAD"]));
        let found = findings(&report, "status.transition-allowed");
        assert_eq!(found.is_empty(), allowed, "from {from}: {report}");
    }
}

#[test]
fn a_superseded_milestone_that_gains_an_item_to_meet_can_be_reopened() {
    let dir = repo("reopen", &declared(), "Superseded", SUPERSEDED_ITEMS);
    common::commit_all(&dir, 1);
    let gained = format!("{SUPERSEDED_ITEMS}- A new thing is built.\n");
    write(&dir, "Superseded", &gained);
    let report = parsed(&run(&dir, &["check", "--base", "HEAD"]));
    assert_eq!(findings(&report, "status.delivery-agreement").len(), 1);
    write(&dir, "InProgress", &gained);
    let report = parsed(&run(&dir, &["check", "--base", "HEAD"]));
    assert!(
        findings(&report, "status.delivery-agreement").is_empty(),
        "{report}"
    );
    assert!(
        findings(&report, "status.transition-allowed").is_empty(),
        "{report}"
    );
}

#[test]
fn a_superseded_status_that_fix_could_not_reach_is_refused_at_load() {
    for (name, config, expected) in [
        (
            "no-edge",
            config(
                SUPERSEDED,
                "      transitions:\n        Planned: [InProgress, Done]\n        InProgress: [Planned, Done]\n        Done: [Planned, InProgress]\n",
            ),
            "does not allow from 'Done'",
        ),
        (
            "no-category",
            declared().replace("waiver_category: superseded-by-decision", "waiver_category: gone"),
            "not in `delivery.items.waiver_categories`",
        ),
        (
            "not-terminal",
            declared().replace("status: Superseded", "status: InProgress"),
            "not a `success` status",
        ),
        (
            "failure-status",
            declared().replace("status: Superseded", "status: WontDo"),
            "not a `success` status",
        ),
        (
            "undeclared",
            declared().replace("status: Superseded", "status: Gone"),
            "not in `values`",
        ),
        (
            "not-done",
            declared().replace(
                "not_done: [Planned, InProgress]",
                "not_done: [Planned, InProgress, Superseded]",
            ),
            "`delivery.not_done`",
        ),
    ] {
        let dir = repo(name, &config, "Done", SUPERSEDED_ITEMS);
        let out = run(&dir, &["check"]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(!out.status.success(), "{name}");
        assert!(
            stderr.contains(expected) || stdout.contains(expected),
            "{name}: {stderr}{stdout}"
        );
    }
}

#[test]
fn a_dependent_of_a_superseded_milestone_is_not_blocked() {
    let base = declared()
        .replace(
            "rules:\n",
            "relation_pairs:\n  - {name: sequencing, forward: Depends-on, inverse: Blocks, reciprocity: none, acyclic: true}\nroadmap:\n  pairs: [sequencing]\nrules:\n  sequence.status-agreement: error\n",
        )
        .replace(
            "known_fields: [Realized-by]",
            "known_fields: [Realized-by, Depends-on, Blocks]\n    pointer_fields: [Depends-on, Blocks]",
        );
    for (upstream, blocked) in [("Superseded", false), ("Planned", true)] {
        let dir = repo(
            &format!("dep-{upstream}"),
            &base,
            upstream,
            SUPERSEDED_ITEMS,
        );
        std::fs::write(
            dir.join("docs/milestones/MILE-2-n.md"),
            "---\nStatus: InProgress\nDepends-on: MILE-1\n---\n# Y\n\n## Done means\n\n- Later work. — waived: not-applicable -- none\n",
        )
        .unwrap();
        common::git(&dir, &["add", "-A"]);
        let report = parsed(&run(&dir, &["check"]));
        let found = findings(&report, "sequence.status-agreement");
        assert_eq!(!found.is_empty(), blocked, "{upstream}: {report}");
    }
}
