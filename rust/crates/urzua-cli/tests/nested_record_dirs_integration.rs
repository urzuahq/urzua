//! `MILE-254`: a record type declared `recursive` holds records in folders
//! beneath its directories. Each test builds a real git repository and runs
//! the compiled binary against it.

mod common;

use std::path::Path;

use common::git;

const RULES: &str =
    "rules: {identity.collision: error, type.record-outside-declared-dir: error, header.required-fields: error}\n";

fn repo(name: &str, recursive: bool) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-nested-{name}"));
    for d in ["docs/adr/2025", "docs/adr/team/infra", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    let recursive = if recursive {
        "    recursive: true\n"
    } else {
        ""
    };
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!(
            "schema_version: 2\n{RULES}record_types:\n  adr:\n    dir: docs/adr\n{recursive}    required_fields: [Status]\n"
        ),
    )
    .unwrap();
    for (path, n) in [
        ("docs/adr/ADR-1-top.md", 1),
        ("docs/adr/2025/ADR-2-dated.md", 2),
        ("docs/adr/team/infra/ADR-3-deep.md", 3),
    ] {
        record(&dir, path, n);
    }
    commit(&dir);
    dir
}

fn record(dir: &Path, path: &str, n: u32) {
    std::fs::write(
        dir.join(path),
        format!("---\nStatus: Accepted\n---\n# {n} — R\n"),
    )
    .unwrap();
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "fixture"]);
}

fn urzua(dir: &Path, args: &[&str]) -> (Option<i32>, serde_json::Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let json = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: {}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code(), json)
}

fn rule_files(report: &serde_json::Value, rule: &str) -> Vec<String> {
    let mut files: Vec<String> = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == rule)
        .map(|f| f["file"].as_str().unwrap().to_string())
        .collect();
    files.sort();
    files
}

#[test]
fn a_recursive_type_reads_records_in_every_folder_beneath_its_dir() {
    let dir = repo("discover", true);
    let (code, report) = urzua(&dir, &["check"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["files_examined"], 3, "{report}");
    let (_, explained) = urzua(&dir, &["explain", "docs/adr/team/infra/ADR-3-deep.md"]);
    assert!(
        explained.to_string().contains("ADR-3"),
        "the nested record is read as ADR-3: {explained}"
    );
}

#[test]
fn without_recursive_a_nested_record_is_reported_outside_its_dir_as_before() {
    let dir = repo("flat", false);
    let (code, report) = urzua(&dir, &["check"]);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["files_examined"], 1, "{report}");
    assert_eq!(
        rule_files(&report, "type.record-outside-declared-dir"),
        [
            "docs/adr/2025/ADR-2-dated.md",
            "docs/adr/team/infra/ADR-3-deep.md"
        ],
        "{report}"
    );
}

#[test]
fn one_number_in_two_folders_of_a_recursive_type_is_a_collision() {
    let dir = repo("collision", true);
    record(&dir, "docs/adr/team/ADR-2-again.md", 2);
    commit(&dir);
    let (code, report) = urzua(&dir, &["check"]);
    assert_eq!(code, Some(1), "{report}");
    let collided = rule_files(&report, "identity.collision");
    assert!(
        collided.iter().any(|f| f == "docs/adr/2025/ADR-2-dated.md")
            || collided.iter().any(|f| f == "docs/adr/team/ADR-2-again.md"),
        "{report}"
    );
    assert!(report.to_string().contains("ADR-2-again.md"), "{report}");
    assert!(report.to_string().contains("ADR-2-dated.md"), "{report}");
}

#[test]
fn new_writes_into_a_chosen_nested_folder_and_numbers_past_every_folder() {
    let dir = repo("new-in", true);
    // A number claimed in a nested folder on another branch is skipped too.
    git(&dir, &["checkout", "-q", "-b", "other"]);
    record(&dir, "docs/adr/team/infra/ADR-8-elsewhere.md", 8);
    commit(&dir);
    git(&dir, &["checkout", "-q", "-"]);

    let (code, out) = urzua(&dir, &["new", "adr", "Next", "--in", "docs/adr/2026"]);
    assert_eq!(code, Some(0), "{out}");
    assert_eq!(out["display_number"], 9, "{out}");
    assert_eq!(out["path"], "docs/adr/2026/ADR-9-next.md", "{out}");
    assert!(dir.join("docs/adr/2026/ADR-9-next.md").is_file());

    let (code, out) = urzua(&dir, &["new", "adr", "Default"]);
    assert_eq!(code, Some(0), "{out}");
    assert_eq!(out["path"], "docs/adr/ADR-10-default.md", "{out}");
}

#[test]
fn new_refuses_a_folder_the_type_does_not_own() {
    let flat = repo("new-flat", false);
    let (code, out) = urzua(&flat, &["new", "adr", "X", "--in", "docs/adr/2026"]);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.to_string().contains("recursive"), "{out}");
    assert!(!flat.join("docs/adr/2026").exists());

    let nested = repo("new-outside", true);
    for outside in ["docs", "notes/adr", "../elsewhere"] {
        let (code, out) = urzua(&nested, &["new", "adr", "X", "--in", outside]);
        assert_eq!(code, Some(2), "{outside}: {out}");
    }
    assert!(!nested.join("notes").exists());
}

#[test]
fn a_recursive_dir_that_contains_another_declared_dir_is_a_load_error() {
    let dir = repo("overlap", true);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!(
            "schema_version: 2\n{RULES}record_types:\n  adr:\n    dir: docs\n    recursive: true\n  rfc:\n    dir: docs/rfc\n"
        ),
    )
    .unwrap();
    let (code, report) = urzua(&dir, &["check"]);
    assert_eq!(code, Some(2), "{report}");
    assert!(
        report.to_string().contains("contains 'docs/rfc'"),
        "{report}"
    );
}

#[test]
fn an_untracked_nested_record_is_included_when_the_repository_opts_in() {
    let dir = repo("untracked", true);
    let path = dir.join(".urzua/config.yaml");
    let config = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        config.replace(
            "schema_version: 2\n",
            "schema_version: 2\ndiscovery: {include_untracked: true}\n",
        ),
    )
    .unwrap();
    commit(&dir);
    record(&dir, "docs/adr/2025/ADR-4-draft.md", 4);
    let (code, report) = urzua(&dir, &["check"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["files_examined"], 4, "{report}");
}
