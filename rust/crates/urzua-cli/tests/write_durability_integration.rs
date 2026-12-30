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

/// Runs `args` and returns its report and the folders it synced, in order, named
/// from `dir`. The build under test writes each one down as it syncs it.
fn synced(dir: &Path, args: &[&str]) -> (serde_json::Value, Vec<String>) {
    let logs = common::TempDir::new("urzua-durable-log");
    let log = logs.join("log");
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .env("URZUA_SYNC_LOG_FOR_TESTS", &log)
        .output()
        .unwrap();
    let report: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(out.status.code(), Some(0), "{args:?}: {report}");
    let folders = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(|line| {
            let folder = Path::new(line.strip_suffix(" true").expect(line));
            let folder = folder.strip_prefix(dir).unwrap_or(folder);
            folder.display().to_string()
        })
        .collect();
    (report, folders)
}

/// The citations and the renames share a folder, so it is synced before the first
/// rename and again after the last.
#[test]
fn migrate_filenames_syncs_the_citations_before_it_renames() {
    let dir = repo("order");
    std::fs::rename(
        dir.join("docs/adr/ADR-1-old.md"),
        dir.join("docs/adr/0001-old.md"),
    )
    .unwrap();
    let cites = "---\nStatus: Accepted\n---\n# 2 - T\n\nsee docs/adr/0001-old.md\n";
    for path in ["docs/adr/ADR-2-new.md", "docs/note/n.md"] {
        std::fs::write(dir.join(path), cites).unwrap();
    }
    common::git(&dir, &["add", "-A"]);
    let (report, folders) = synced(&dir, &["migrate", "filenames", "--apply"]);
    assert!(dir.join("docs/adr/ADR-0001-old.md").exists(), "{report}");
    assert_eq!(folders, ["docs/adr", "docs/note", "docs/adr"]);
}

#[test]
fn a_folder_is_synced_once_however_many_files_it_got() {
    let dir = repo("once");
    let (report, folders) = synced(&dir, &["migrate", "ids", "--apply"]);
    assert_eq!(report["written"], 3, "{report}");
    assert_eq!(folders, ["docs/adr", "docs/note"]);
}

#[test]
fn hooks_and_the_harness_sync_the_folders_they_write_in_and_remove_from() {
    let dir = repo("hooks");
    let hooks = dir.join(".git/hooks");
    std::fs::remove_dir_all(&hooks).unwrap();
    for (args, wanted) in [
        (&["hooks", "install"], &[".git", ".git/hooks"][..]),
        (&["hooks", "uninstall"], &[".git/hooks"]),
    ] {
        let (report, folders) = synced(&dir, args);
        assert_eq!(folders, wanted, "{args:?}: {report}");
    }
    assert_eq!(std::fs::read_dir(&hooks).unwrap().count(), 0);

    let dir = repo("harness");
    let install = &["harness", "install", "--adapter", "claude-code"];
    let (report, folders) = synced(&dir, install);
    let wanted = ["", ".claude", ".claude/commands", ".urzua"];
    assert_eq!(folders, wanted, "{report}");
    // The folders it empties are removed, so only those above them are left to sync.
    let (report, folders) = synced(&dir, &["harness", "uninstall"]);
    assert_eq!(folders, ["", ".urzua"], "{report}");
    assert!(!dir.join(".urzua/harness.lock").exists());
    assert!(not_synced(&report).is_empty(), "{report}");
}

#[test]
fn init_syncs_the_folder_above_each_one_it_makes() {
    let dir = common::TempDir::new("urzua-durable-init");
    common::git(&dir, &["init", "-q"]);
    let (report, folders) = synced(&dir, &["init", "--types", "adr"]);
    assert_eq!(
        folders,
        ["", ".urzua", ".urzua/templates", "docs", "docs/adr"],
        "{report}"
    );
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
