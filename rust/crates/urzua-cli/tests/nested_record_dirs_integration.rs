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
    assert_eq!(
        rule_files(&report, "identity.collision"),
        [
            "docs/adr/2025/ADR-2-dated.md",
            "docs/adr/team/ADR-2-again.md"
        ],
        "one finding per claimant: {report}"
    );
    for finding in report["findings"].as_array().unwrap() {
        if finding["rule"] == "identity.collision" {
            let message = finding["message"].as_str().unwrap();
            assert!(
                message.contains("docs/adr/2025/ADR-2-dated.md")
                    && message.contains("docs/adr/team/ADR-2-again.md"),
                "each finding names both paths: {message}"
            );
        }
    }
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

#[test]
fn without_recursive_a_folder_or_link_named_like_a_record_still_reserves_its_number() {
    let dir = repo("reserve", false);
    std::fs::create_dir_all(dir.join("docs/adr/ADR-7-folder")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("nowhere", dir.join("docs/adr/ADR-9-link.md")).unwrap();
    let (code, out) = urzua(&dir, &["new", "adr", "Next"]);
    assert_eq!(code, Some(0), "{out}");
    let expected = if cfg!(unix) { 10 } else { 8 };
    assert_eq!(out["display_number"], expected, "{out}");
}

#[cfg(unix)]
#[test]
fn new_refuses_an_in_folder_reached_through_a_symlink() {
    let dir = repo("in-link", true);
    std::fs::create_dir_all(dir.join("docs/rfc")).unwrap();
    std::os::unix::fs::symlink("../rfc", dir.join("docs/adr/link")).unwrap();
    for folder in ["docs/adr/link", "docs/adr/link/sub"] {
        let (code, out) = urzua(&dir, &["new", "adr", "X", "--in", folder]);
        assert_eq!(code, Some(2), "{folder}: {out}");
        assert!(out.to_string().contains("symbolic link"), "{out}");
    }
    assert_eq!(std::fs::read_dir(dir.join("docs/rfc")).unwrap().count(), 0);
}

#[test]
fn an_exclusion_matching_nothing_in_a_recursive_type_is_reported_as_in_or_beneath() {
    let dir = repo("exclude", true);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        "schema_version: 2\nrules: {type.dir-matches-nothing: warn}\nrecord_types:\n  adr:\n    dir: docs/adr\n    recursive: true\n    exclude_files: [README.md]\n",
    )
    .unwrap();
    commit(&dir);
    let (_, report) = urzua(&dir, &["check"]);
    let message = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| {
            f["message"]
                .as_str()
                .unwrap()
                .contains("exclude_files entry 'README.md'")
        })
        .unwrap_or_else(|| panic!("{report}"))["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        message.contains("no such file is in or beneath 'docs/adr'"),
        "{message}"
    );
}
