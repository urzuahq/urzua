//! `document.resolution` (`MILE-37`) against the real binary: the root documents a
//! configuration declares are read, and a citation or a relative link in one
//! that no longer resolves is reported with the file and line.
//!
//! Verifies: MILE-37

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

fn run_urzua(dir: &Path, args: &[&str]) -> std::process::Output {
    common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run")
}

fn report(out: &std::process::Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout).expect("json")
}

const RULE: &str = "document.resolution";

fn findings(out: &std::process::Output) -> Vec<serde_json::Value> {
    report(out)["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == RULE)
        .cloned()
        .collect()
}

fn repo(name: &str, rule_extra: &str, files: &[(&str, &str)]) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-rootdoc-{name}"));
    for d in ["docs/adr", "docs/guides", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!(
            "schema_version: 2\nrules:\n  {RULE}:\n    level: error\n{rule_extra}\
             record_types:\n  adr:\n    dir: \"docs/adr\"\n    prefix: \"ADR\"\n    \
             required_fields: [\"Status\"]\n    header_shape: \"yaml-frontmatter\"\n"
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("docs/adr/ADR-2-y.md"),
        "---\nStatus: Superseded\n---\n# 2 — Y\n",
    )
    .unwrap();
    std::fs::write(dir.join("docs/guides/setup.md"), "# Setup\n").unwrap();
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn population(out: &std::process::Output) -> serde_json::Value {
    report(out)["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["rule"] == RULE)
        .unwrap_or_else(|| panic!("{RULE} did not run: {}", report(out)))["population"]
        .clone()
}

const DOCS: &str = "    documents: [\"README.md\"]\n";

#[test]
fn a_dangling_citation_and_a_dead_link_are_reported_with_their_lines() {
    let dir = repo(
        "basic",
        DOCS,
        &[(
            "README.md",
            "# T\nSee ADR-2 and [setup](docs/guides/setup.md).\nBut ADR-9 is gone.\n\
             And [old](docs/guides/renamed.md) too, plus [web](https://x.y/z) and [top](#t).\n",
        )],
    );
    let out = run_urzua(&dir, &["check"]);
    let found = findings(&out);
    let at: Vec<(u64, String)> = found
        .iter()
        .map(|f| {
            (
                f["line"].as_u64().unwrap(),
                f["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(found.len(), 2, "{}", report(&out));
    assert!(found.iter().all(|f| f["file"] == "README.md"));
    assert!(at[0].0 == 3 && at[0].1.contains("ADR-9"), "{at:?}");
    assert!(
        at[1].0 == 4 && at[1].1.contains("docs/guides/renamed.md"),
        "{at:?}"
    );
    assert_eq!(out.status.code(), Some(1), "{}", report(&out));
    let p = population(&out);
    assert_eq!(p["eligible"], 4, "{p}");
    assert_eq!(p["examined"], 4, "{p}");
}

#[test]
fn a_link_resolves_against_the_documents_own_directory_and_a_folder_counts() {
    let dir = repo(
        "relative",
        "    documents: [\"docs/guides/index.md\"]\n",
        &[(
            "docs/guides/index.md",
            "[a](setup.md) [b](../adr/ADR-2-y.md) [c](../adr) [d](../adr/ADR-3-gone.md) [e](../../../x.md)\n",
        )],
    );
    let out = run_urzua(&dir, &["check"]);
    let found = findings(&out);
    let messages: Vec<&str> = found
        .iter()
        .map(|f| f["message"].as_str().unwrap())
        .collect();
    assert_eq!(found.len(), 2, "{}", report(&out));
    assert!(messages[0].contains("ADR-3-gone.md"), "{messages:?}");
    assert!(messages[1].contains("../../../x.md"), "{messages:?}");
}

#[test]
fn a_declared_document_that_does_not_exist_is_reported() {
    let dir = repo(
        "missing",
        "    documents: [\"README.md\", \"CONTRIBUTING.md\"]\n",
        &[("README.md", "# T\n")],
    );
    let out = run_urzua(&dir, &["check"]);
    let found = findings(&out);
    assert_eq!(found.len(), 1, "{}", report(&out));
    assert!(found[0]["message"]
        .as_str()
        .unwrap()
        .contains("CONTRIBUTING.md"));
    assert_eq!(population(&out)["examined"], 0);
}

#[test]
fn code_and_external_ids_are_not_citations() {
    let dir = repo(
        "skipped",
        "    documents: [\"README.md\"]\n    external_ids: [\"ADR-4122\"]\n",
        &[(
            "README.md",
            "`[x](gone.md)`\n```\nADR-77 [y](gone.md)\n```\nADR-4122 is a standard. ADR-0002 resolves.\n",
        )],
    );
    let out = run_urzua(&dir, &["check"]);
    assert!(findings(&out).is_empty(), "{}", report(&out));
    let p = population(&out);
    assert_eq!(p["eligible"], 2, "{p}");
    assert_eq!(
        p["examined"], 1,
        "an external id is set aside, not examined: {p}"
    );
}

#[test]
fn a_declared_external_range_is_set_aside_like_citation_resolution_does() {
    let dir = repo(
        "range",
        "    documents: [\"README.md\"]\n    external_ids: [\"ADR-4000..4999\"]\n",
        &[(
            "README.md",
            "ADR-4122 and ADR-4999 are standards; ADR-5000 is not.\n",
        )],
    );
    let out = run_urzua(&dir, &["check"]);
    let found = findings(&out);
    assert_eq!(found.len(), 1, "{}", report(&out));
    assert!(found[0]["message"].as_str().unwrap().contains("ADR-5000"));
    let p = population(&out);
    assert_eq!(
        (p["eligible"].as_u64(), p["examined"].as_u64()),
        (Some(3), Some(1)),
        "{p}"
    );
}

#[test]
fn the_option_is_required() {
    let dir = repo("undeclared", "", &[("README.md", "# T\n")]);
    let out = run_urzua(&dir, &["check"]);
    assert_eq!(out.status.code(), Some(2), "{}", report(&out));
    assert!(report(&out)["error"]
        .as_str()
        .unwrap()
        .contains("documents"));
}

#[test]
fn a_document_path_is_normalised_and_one_outside_the_repository_is_refused() {
    let dir = repo(
        "normalised",
        "    documents: [\"./README.md\"]\n",
        &[("README.md", "See ADR-9.\n")],
    );
    let out = run_urzua(&dir, &["check"]);
    assert_eq!(findings(&out).len(), 1, "{}", report(&out));

    let dir = repo(
        "outside",
        "    documents: [\"../README.md\"]\n",
        &[("README.md", "# T\n")],
    );
    let out = run_urzua(&dir, &["check"]);
    assert_eq!(out.status.code(), Some(2), "{}", report(&out));
    assert!(report(&out)["error"]
        .as_str()
        .unwrap()
        .contains("documents"));
}

#[test]
fn a_path_scoped_run_still_reads_every_declared_document() {
    let dir = repo("scoped", DOCS, &[("README.md", "See ADR-9.\n")]);
    let out = run_urzua(&dir, &["check", "docs/adr"]);
    assert_eq!(findings(&out).len(), 1, "{}", report(&out));
    assert_eq!(population(&out)["examined"], 1, "{}", report(&out));
}

fn untrack(dir: &Path, file: &str) {
    git(dir, &["rm", "-q", "--cached", file]);
    git(dir, &["commit", "-q", "-m", "untrack"]);
}

fn unresolved_targets(out: &std::process::Output) -> Vec<String> {
    findings(out)
        .iter()
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_link_to_a_file_tracked_but_deleted_from_disk_is_reported() {
    let dir = repo(
        "deleted",
        DOCS,
        &[("README.md", "[a](docs/guides/setup.md)\n")],
    );
    assert!(findings(&run_urzua(&dir, &["check"])).is_empty());
    std::fs::remove_file(dir.join("docs/guides/setup.md")).unwrap();
    let out = run_urzua(&dir, &["check"]);
    assert_eq!(unresolved_targets(&out).len(), 1, "{}", report(&out));
}

#[test]
fn a_link_to_an_untracked_file_is_reported() {
    let dir = repo(
        "untracked",
        DOCS,
        &[("README.md", "[a](docs/guides/setup.md)\n")],
    );
    untrack(&dir, "docs/guides/setup.md");
    assert!(dir.join("docs/guides/setup.md").exists());
    let out = run_urzua(&dir, &["check"]);
    assert_eq!(unresolved_targets(&out).len(), 1, "{}", report(&out));
}

#[test]
fn a_link_to_a_gitignored_file_is_reported() {
    let dir = repo(
        "ignored",
        DOCS,
        &[("README.md", "[a](docs/guides/setup.md)\n")],
    );
    untrack(&dir, "docs/guides/setup.md");
    std::fs::write(dir.join(".gitignore"), "docs/guides/setup.md\n").unwrap();
    git(&dir, &["add", ".gitignore"]);
    git(&dir, &["commit", "-q", "-m", "ignore"]);
    let out = run_urzua(&dir, &["check"]);
    assert_eq!(unresolved_targets(&out).len(), 1, "{}", report(&out));
}

#[test]
fn a_link_whose_case_differs_from_the_tracked_path_is_reported() {
    let dir = repo(
        "case",
        DOCS,
        &[
            ("README.md", "[ok](Upper.md) [bad](upper.md)\n"),
            ("Upper.md", "# U\n"),
        ],
    );
    let out = run_urzua(&dir, &["check"]);
    let found = unresolved_targets(&out);
    assert_eq!(found.len(), 1, "{}", report(&out));
    assert!(found[0].contains("upper.md"), "{found:?}");
}

#[test]
fn encoded_angle_bracketed_fragment_query_and_directory_links_resolve() {
    let dir = repo(
        "forms",
        DOCS,
        &[
            (
                "README.md",
                "[a](my%20file.md) [b](<my file.md>) [c](Upper.md#heading) \
                 [d](Upper.md?plain=1) [e](docs/guides/) [f](docs/guides) \
                 [g](docs/guides/setup.md#top)\n",
            ),
            ("my file.md", "# M\n"),
            ("Upper.md", "# U\n"),
        ],
    );
    let out = run_urzua(&dir, &["check"]);
    assert!(findings(&out).is_empty(), "{}", report(&out));
    assert_eq!(population(&out)["examined"], 7);
}

#[test]
fn a_link_to_a_missing_file_with_a_fragment_is_still_reported() {
    let dir = repo(
        "fragment-gone",
        DOCS,
        &[("README.md", "[a](docs/guides/gone.md#top)\n")],
    );
    let out = run_urzua(&dir, &["check"]);
    assert_eq!(unresolved_targets(&out).len(), 1, "{}", report(&out));
}

#[cfg(unix)]
#[test]
fn a_link_to_the_repository_root_resolves_and_one_above_it_does_not() {
    let dir = repo(
        "root-links",
        "    documents: [\"README.md\", \"docs/a.md\"]\n",
        &[
            ("README.md", "[a](.) [b](./) [c](docs/..) [d](..)\n"),
            ("docs/a.md", "[a](..) [b](../) [c](.) [d](../docs/..)\n"),
        ],
    );
    let out = run_urzua(&dir, &["check"]);
    let found = unresolved_targets(&out);
    assert_eq!(found.len(), 1, "{}", report(&out));
    assert!(found[0].contains("link to .. "), "{found:?}");
    assert_eq!(findings(&out)[0]["file"], "README.md");
}

#[test]
fn a_declared_document_tracked_but_deleted_from_disk_is_reported_missing() {
    let dir = repo("doc-deleted", DOCS, &[("README.md", "# T\n")]);
    std::fs::remove_file(dir.join("README.md")).unwrap();
    let out = run_urzua(&dir, &["check"]);
    let found = findings(&out);
    assert_eq!(found.len(), 1, "{}", report(&out));
    assert!(
        found[0]["message"]
            .as_str()
            .unwrap()
            .contains("is not a tracked file present on disk"),
        "{}",
        report(&out)
    );
}

#[test]
fn an_untracked_declared_document_is_reported_missing() {
    let dir = repo("doc-untracked", DOCS, &[("README.md", "# T\n")]);
    untrack(&dir, "README.md");
    assert!(dir.join("README.md").exists());
    let out = run_urzua(&dir, &["check"]);
    let found = findings(&out);
    assert_eq!(found.len(), 1, "{}", report(&out));
    assert!(
        found[0]["message"]
            .as_str()
            .unwrap()
            .contains("is not a tracked file present on disk"),
        "{}",
        report(&out)
    );
}

#[test]
fn a_declared_document_that_is_a_symlink_is_counted_unreadable_and_named() {
    let dir = repo("symlink", DOCS, &[("real.md", "See ADR-9.\n")]);
    std::os::unix::fs::symlink("real.md", dir.join("README.md")).unwrap();
    git(&dir, &["add", "README.md"]);
    git(&dir, &["commit", "-q", "-m", "link"]);
    let out = run_urzua(&dir, &["check"]);
    let p = population(&out);
    assert_eq!(p["unreadable"], 1, "{p}");
    assert_eq!(p["examined"], 0, "{p}");
    let notices = report(&out)["notices"].to_string();
    assert!(notices.contains("README.md"), "{notices}");
    assert!(notices.contains("symlink"), "{notices}");
    assert!(!notices.contains("UTF-8"), "{notices}");
}

#[test]
fn a_declared_document_that_is_not_utf8_is_counted_unreadable_and_named() {
    let dir = repo("binary", DOCS, &[]);
    std::fs::write(
        dir.join("README.md"),
        [0xff, 0xfe, b'A', b'D', b'R', b'-', b'9'],
    )
    .unwrap();
    git(&dir, &["add", "README.md"]);
    git(&dir, &["commit", "-q", "-m", "bin"]);
    let out = run_urzua(&dir, &["check"]);
    assert_eq!(population(&out)["unreadable"], 1, "{}", report(&out));
    let notices = report(&out)["notices"].to_string();
    assert!(notices.contains("not valid UTF-8"), "{notices}");
}
