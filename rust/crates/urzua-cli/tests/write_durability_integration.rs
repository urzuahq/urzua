//! `BUG-328`: a command syncs each folder it renamed a file in before it
//! reports. A folder that can be written and entered but not opened makes the
//! sync fail while the write succeeds, so the report shows whether it was tried.
//!
//! Verifies: SPEC-8

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const CONFIG: &str = "schema_version: 2
rules:
  relation.supersession-reciprocity: error
  index.freshness: {level: error, indexes: [{path: docs/index/adr.md, type: adr, format: '- {file}', begin: '<!-- begin -->', end: '<!-- end -->'}]}
record_types:
  adr:
    dir: docs/adr
    prefix: ADR
    required_fields: [Status]
    known_fields: [Swap]
    relation_fields: {supersession: Swap}
    identity: {from: filename, pattern: '^(?P<prefix>ADR)-(?P<number>\\d+)-(?P<slug>.+)$'}
    statuses: {values: [Proposed, Accepted, Superseded], success: [Accepted], failure: [Superseded], initial: [Proposed], transitions: {Proposed: [Accepted], Accepted: [Superseded]}, superseded: Superseded}
  note:
    dir: docs/note
    required_fields: [Status]
";
const INDEX: &str = "# Index\n\n<!-- begin -->\n<!-- end -->\n";

fn repo(name: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-durable-{name}"));
    for d in ["docs/adr", "docs/note", "docs/index", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    let record = |n: u32| {
        format!("---\nStatus: Accepted\n---\n# {n} - T\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Filed. | **structural** |\n")
    };
    for (path, text) in [
        (".urzua/config.yaml", CONFIG.to_string()),
        ("docs/index/adr.md", INDEX.to_string()),
        ("docs/adr/ADR-1-old.md", record(1)),
        ("docs/adr/ADR-2-new.md", record(2)),
        ("docs/note/n.md", record(3)),
    ] {
        std::fs::write(dir.join(path), text).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["add", "-A"]);
    dir
}

fn run(dir: &Path, args: &[&str]) -> (i32, serde_json::Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let report = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    (out.status.code().unwrap(), report)
}

fn chmod(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// The folders the report says were not synced, and how many times it says so.
fn not_synced(report: &serde_json::Value) -> Vec<serde_json::Value> {
    report["notices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["subject"] == "folder-not-synced")
        .map(|n| n["detail"]["folders"].clone())
        .collect()
}

const SUPERSEDE: &[&str] = &[
    "supersede",
    "docs/adr/ADR-1-old.md",
    "--with",
    "docs/adr/ADR-2-new.md",
    "--apply",
    "--reason",
    "ADR-2 replaces it",
    "--by",
    "a-person",
];

#[test]
fn a_folder_that_cannot_be_synced_is_named_and_the_write_stands() {
    if !common::permission_test_can_run(
        "a_folder_that_cannot_be_synced_is_named_and_the_write_stands",
    ) {
        return;
    }
    let commands: &[(&[&str], &str)] = &[
        (&["migrate", "ids", "--apply"], "docs/adr"),
        (SUPERSEDE, "docs/adr"),
        (&["index", "--apply"], "docs/index"),
    ];
    for (n, (args, folder)) in commands.iter().enumerate() {
        let opened = repo(&format!("open-{n}"));
        let (exit, report) = run(&opened, args);
        assert_eq!(exit, 0, "{args:?}: {report}");
        assert!(not_synced(&report).is_empty(), "{args:?}: {report}");

        let dir = repo(&format!("closed-{n}"));
        chmod(&dir.join(folder), 0o300);
        let (closed_exit, closed) = run(&dir, args);
        chmod(&dir.join(folder), 0o755);
        assert_eq!(closed_exit, exit, "{args:?}: {closed}");
        assert_eq!(closed["status"], report["status"], "{args:?}");
        // Once, however many files of the folder the command wrote.
        assert_eq!(
            not_synced(&closed),
            [serde_json::json!([dir.join(folder).display().to_string()])],
            "{args:?}: {closed}"
        );
        let changed = common::isolated_git()
            .args(["diff", "--name-only", "--", folder])
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(!changed.stdout.is_empty(), "{args:?} wrote nothing");
    }
}

/// A rename of a record is one too, and a failure met between the citations and
/// the renames is still in the report at the end.
#[test]
fn a_renamed_record_s_folder_and_a_rewritten_citation_s_are_both_synced() {
    if !common::permission_test_can_run(
        "a_renamed_record_s_folder_and_a_rewritten_citation_s_are_both_synced",
    ) {
        return;
    }
    let dir = repo("filenames");
    std::fs::rename(
        dir.join("docs/adr/ADR-1-old.md"),
        dir.join("docs/adr/0001-old.md"),
    )
    .unwrap();
    std::fs::write(dir.join("docs/note/n.md"), "see docs/adr/0001-old.md\n").unwrap();
    common::git(&dir, &["add", "-A"]);
    for folder in ["docs/adr", "docs/note"] {
        chmod(&dir.join(folder), 0o300);
    }
    let (exit, report) = run(&dir, &["migrate", "filenames", "--apply"]);
    for folder in ["docs/adr", "docs/note"] {
        chmod(&dir.join(folder), 0o755);
    }
    assert_eq!(exit, 0, "{report}");
    assert!(dir.join("docs/adr/ADR-0001-old.md").exists(), "{report}");
    let named = ["docs/adr", "docs/note"].map(|f| dir.join(f).display().to_string());
    assert_eq!(not_synced(&report), [serde_json::json!(named)], "{report}");
}
