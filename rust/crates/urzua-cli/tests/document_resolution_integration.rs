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
