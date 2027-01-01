//! `urzua fix --from-commit <rev>` (MILE-413): the evidence a closing trailer
//! implies. A declared trailer on a commit names records; the files the commit
//! changed become pinned `code:` and `test:` locators on exactly those
//! records, through the row `fix --pin` writes, and no `Status` moves until
//! `fix --apply` computes it. Real git fixtures, real binary.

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

fn run(dir: &Path, args: &[&str]) -> (serde_json::Value, bool) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    let report: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"));
    common::assert_next_action_agrees(&report);
    (report, out.status.success())
}

const BASE_CONFIG: &str = "schema_version: 2\nrules:\n  status.delivery-agreement: error\n  embodiment.locator-exists: error\n  embodiment.back-pointer-resolution:\n    level: info\n    implements_marker: \"Implements:\"\n    verifies_marker: \"Verifies:\"\n    back_pointer_paths: [\"src\"]\n    test_paths: [\"src/tests\"]\n  claim.status-agreement:\n    level: error\n    claim_paths: [\".changeset\"]\n    closed_statuses: [\"Done\"]\nrecord_types:\n  milestone:\n    dir: \"docs/milestones\"\n    prefix: \"MILE\"\n    required_fields: [\"Status\"]\n    known_fields: [\"Realized-by\"]\n    header_shape: \"yaml-frontmatter\"\n    statuses:\n      values: [Planned, InProgress, Blocked, Done, WontDo]\n      success: [Done]\n      failure: [WontDo]\n      delivery:\n        delivered_tiers: [Implemented, Verified]\n        unevidenced_tiers: [\"Not started\"]\n        not_done: [Planned, InProgress, Blocked]\n        set_status: Done\n";

const WITH_TRAILERS: &str = "    trailers: [Closes]\n";

fn config(declare_trailers: bool) -> String {
    if declare_trailers {
        BASE_CONFIG.replace(
            "    closed_statuses: [\"Done\"]\n",
            &format!("    closed_statuses: [\"Done\"]\n{WITH_TRAILERS}"),
        )
    } else {
        BASE_CONFIG.to_string()
    }
}

const ONE: &str = "docs/milestones/MILE-1-first.md";
const TWO: &str = "docs/milestones/MILE-2-second.md";

const REVISION_LOG: &str =
    "\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n";

fn milestone(n: u32) -> String {
    format!("---\nStatus: Planned\n---\n# {n} — M\n\n## What\n\nx\n{REVISION_LOG}")
}

/// `main` holds two Planned milestones with no evidence; the checked-out
/// commit changes a source file, a test file and a note, and carries `message`.
fn fixture(name: &str, declare_trailers: bool, message: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-from-commit-{name}"));
    for d in ["docs/milestones", "src/tests", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(dir.join(".urzua/config.yaml"), config(declare_trailers)).unwrap();
    std::fs::write(dir.join(ONE), milestone(1)).unwrap();
    std::fs::write(dir.join(TWO), milestone(2)).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(dir.join("src/tests/a_test.rs"), "fn t() {}\n").unwrap();
    std::fs::write(dir.join("note.md"), "note\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", message]);
    dir
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

fn apply(dir: &Path) -> (serde_json::Value, bool) {
    run(
        dir,
        &[
            "fix",
            "--from-commit",
            "HEAD",
            "--apply",
            "--by",
            "ana",
            "--actor",
            "agent",
            "--reason",
            "the commit's source and test files are what the claim rests on.",
        ],
    )
}

#[test]
fn the_dry_run_lists_the_code_and_test_locators_per_record_and_writes_nothing() {
    let dir = fixture("dry", true, "Do it\n\nCloses: MILE-1");
    let before = (read(&dir, ONE), read(&dir, TWO));
    let (report, ok) = run(&dir, &["fix", "--from-commit", "HEAD"]);
    assert!(ok, "{report}");
    assert_eq!(report["status"], "pins-available", "{report}");
    let records = report["records"].as_array().unwrap();
    assert_eq!(records.len(), 1, "{report}");
    assert_eq!(records[0]["record"], ONE, "{report}");
    assert_eq!(
        records[0]["added"],
        serde_json::json!(["code:src/a.rs", "test:src/tests/a_test.rs"]),
        "the note outside back_pointer_paths is not evidence: {report}"
    );
    let pins = records[0]["pins"].to_string();
    assert!(pins.contains("src/a.rs@sha256:"), "{report}");
    assert!(report["next_action"]
        .as_str()
        .unwrap()
        .contains("--from-commit"));
    assert_eq!((read(&dir, ONE), read(&dir, TWO)), before);
}

#[test]
fn a_merge_commit_cites_only_what_the_merge_brought_in_observed_failing() {
    let dir = fixture("merge", true, "work");
    git(&dir, &["checkout", "-q", "-b", "feat"]);
    std::fs::write(dir.join("src/feat.rs"), "fn f() {}\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "feat"]);
    git(&dir, &["checkout", "-q", "main"]);
    std::fs::write(dir.join("src/main_only.rs"), "fn m() {}\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "main"]);
    git(
        &dir,
        &[
            "merge",
            "-q",
            "--no-ff",
            "feat",
            "-m",
            "Merge feat\n\nCloses: MILE-1",
        ],
    );
    let (report, ok) = run(&dir, &["fix", "--from-commit", "HEAD"]);
    assert!(ok, "{report}");
    assert_eq!(
        report["records"][0]["added"],
        serde_json::json!(["code:src/feat.rs"]),
        "src/main_only.rs was on main before the merge: {report}"
    );
}

#[test]
fn apply_adds_and_pins_through_the_pin_row_and_touches_no_other_record() {
    let dir = fixture("apply", true, "Do it\n\nCloses: MILE-1");
    let other = read(&dir, TWO);
    let (report, ok) = apply(&dir);
    assert!(ok, "{report}");
    assert_eq!(report["status"], "applied", "{report}");
    let text = read(&dir, ONE);
    assert!(
        text.contains("Realized-by: 'code:src/a.rs@sha256:"),
        "{text}"
    );
    assert!(
        text.contains(", test:src/tests/a_test.rs@sha256:"),
        "{text}"
    );
    assert!(
        text.contains("Pinned (attested by ana, identity: asserted, actor: agent"),
        "{text}"
    );
    assert!(
        text.contains("the commit's source and test files"),
        "{text}"
    );
    assert_eq!(
        read(&dir, TWO),
        other,
        "a record no trailer names is untouched"
    );
    let (listed, _) = run(&dir, &["fix", "--pin"]);
    assert_eq!(
        listed["status"], "ok",
        "everything it wrote is pinned: {listed}"
    );
}

#[test]
fn status_is_unchanged_until_fix_apply_computes_it_from_the_evidence() {
    let dir = fixture("status", true, "Do it\n\nCloses: MILE-1");
    let (_, ok) = apply(&dir);
    assert!(ok);
    assert!(read(&dir, ONE).contains("\nStatus: Planned\n"));
    let (_, ok) = run(&dir, &["fix", "--apply", "--ids", ONE, "--by", "ana"]);
    assert!(ok);
    let after = read(&dir, ONE);
    assert!(after.contains("\nStatus: Done\n"), "{after}");
    assert!(read(&dir, TWO).contains("\nStatus: Planned\n"));
}

#[test]
fn a_trailer_naming_no_record_is_a_failure_that_names_the_reference() {
    let dir = fixture(
        "unresolved",
        true,
        "Do it\n\nCloses: MILE-1\nCloses: MILE-99",
    );
    let (report, ok) = run(&dir, &["fix", "--from-commit", "HEAD"]);
    assert!(!ok, "{report}");
    let failed = report["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 1, "{report}");
    assert!(
        failed[0]["error"].as_str().unwrap().contains("MILE-99"),
        "{report}"
    );
    assert_eq!(report["records"].as_array().unwrap().len(), 1, "{report}");
}

#[test]
fn without_a_declared_trailer_the_report_says_so_instead_of_an_empty_success() {
    let dir = fixture("undeclared", false, "Do it\n\nCloses: MILE-1");
    let before = read(&dir, ONE);
    let (report, ok) = run(&dir, &["fix", "--from-commit", "HEAD"]);
    assert!(ok, "{report}");
    assert_eq!(report["status"], "no-trailers-declared", "{report}");
    assert!(
        report.to_string().contains("no commit trailer is declared"),
        "{report}"
    );
    assert_eq!(read(&dir, ONE), before);
}

#[test]
fn a_rev_that_resolves_to_nothing_is_refused_even_without_a_declared_trailer_observed_failing() {
    let dir = fixture("bad-rev", false, "Do it\n\nCloses: MILE-1");
    let (report, ok) = run(&dir, &["fix", "--from-commit", "no-such-rev"]);
    assert!(!ok, "{report}");
    assert_eq!(report["status"], "not-run", "{report}");
}

#[test]
fn a_record_that_already_cites_the_files_is_reported_unchanged() {
    let dir = fixture("again", true, "Do it\n\nCloses: MILE-1");
    assert!(apply(&dir).1);
    let (report, ok) = run(&dir, &["fix", "--from-commit", "HEAD"]);
    assert!(ok, "{report}");
    assert_eq!(report["status"], "ok", "{report}");
    assert_eq!(report["records"][0]["action"], "unchanged", "{report}");
}

#[test]
fn from_commit_names_its_records_by_trailer_so_ids_is_refused() {
    let dir = fixture("usage", true, "Do it\n\nCloses: MILE-1");
    let (report, ok) = run(&dir, &["fix", "--from-commit", "HEAD", "--ids", ONE]);
    assert!(!ok, "{report}");
    let (report, ok) = run(&dir, &["fix", "--from-commit", "HEAD", "--apply"]);
    assert!(!ok, "{report}");
    assert!(report.to_string().contains("--reason"), "{report}");
}

#[cfg(unix)]
#[test]
fn a_linked_record_is_given_evidence_only_where_its_file_may_be_written() {
    for (gate, outside, written) in [
        ("elsewhere", false, true),
        ("shared", false, false),
        ("elsewhere", true, false),
    ] {
        let dir = fixture("linked", true, "Do it\n\nCloses: MILE-1");
        let text = read(&dir, ".urzua/config.yaml");
        let off = "rules:\n  identity.record-symlink-escapes: off\n";
        std::fs::write(
            dir.join(".urzua/config.yaml"),
            text.replacen("rules:\n", off, 1),
        )
        .unwrap();
        common::gate_paths(&dir, &[gate]);
        let away = common::TempDir::new("urzua-from-commit-away");
        let to = match outside {
            true => away.to_path_buf(),
            false => dir.join("shared"),
        };
        std::fs::create_dir_all(&to).unwrap();
        let real = to.join("behind.md");
        std::fs::rename(dir.join(ONE), &real).unwrap();
        std::os::unix::fs::symlink(&real, dir.join(ONE)).unwrap();
        let (report, ok) = apply(&dir);
        assert_eq!(ok, written, "{gate} {outside}: {report}");
        let after = std::fs::read_to_string(&real).unwrap();
        assert_eq!(after != milestone(1), written, "{gate} {outside}: {report}");
        assert!(dir.join(ONE).is_symlink(), "{gate} {outside}");
        if gate == "shared" {
            assert!(report.to_string().contains("path gate"), "{report}");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_computed_status_the_default_configuration_gates_is_not_written_under_another_one() {
    for (to, written) in [("Done", false), ("WontDo", true)] {
        let dir = fixture("default-status", true, "Do it\n\nCloses: MILE-1");
        let (report, ok) = apply(&dir);
        assert!(ok, "{report}");
        let text = read(&dir, ".urzua/config.yaml");
        std::fs::write(dir.join("loose.yaml"), &text).unwrap();
        common::gate_paths(&dir, &["elsewhere"]);
        let gate = format!("  gates:\n    - {{type: milestone, to: [{to}], by: leads}}\n");
        let text = read(&dir, ".urzua/config.yaml").replace("  gates:\n", &gate);
        std::fs::write(dir.join(".urzua/config.yaml"), text).unwrap();
        let args = [
            "--config",
            "loose.yaml",
            "fix",
            "--apply",
            "--ids",
            ONE,
            "--by",
            "ana",
            "--actor",
            "agent",
        ];
        let (report, ok) = run(&dir, &args);
        assert_eq!(ok, written, "{to}: {report}");
        assert_eq!(
            report.to_string().contains("status gate"),
            !written,
            "{report}"
        );
        assert_eq!(read(&dir, ONE).contains("Status: Done"), written, "{to}");
    }
}
