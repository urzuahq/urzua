//! `identity: {from: name}` (`ADR-112`, `MILE-380`): a record type whose ids
//! are its file names, with no number. Runs the real binary over fixture
//! repositories with a hand-written configuration; no code names the type.

mod common;

use serde_json::Value;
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

fn fixture_repo(name: &str, config: &str, files: &[(&str, &str)]) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-cli-name-ids-{name}"));
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    for (path, content) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    let json = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: stdout {} stderr {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code(), json)
}

const RULES: &str = "rules: {identity.collision: error, pointer.resolution: error, filename.title-consistency: error, filename.identity-pattern: error}\n";

fn config(identity: &str, extra_dirs: &str) -> String {
    format!(
        "schema_version: 2\n{RULES}record_types:\n  command:\n    dir: cmds\n{extra_dirs}    prefix: CMD\n    required_fields: [description]\n    known_fields: [description, name, Stable-Id]\n    pointer_fields: []\n    narrative_fields: []\n{identity}  adr:\n    dir: docs/adr\n    prefix: ADR\n    required_fields: [Status]\n    known_fields: [Status, Implements, Blocked-on, Stable-Id]\n    pointer_fields: [Implements]\n    narrative_fields: [Blocked-on]\n"
    )
}

const NAME_IDS: &str = "    identity: {from: name}\n";

fn command(description: &str) -> String {
    format!("---\ndescription: {description}\n---\n# Command\n")
}

fn findings_of<'a>(report: &'a Value, rule: &str) -> Vec<&'a Value> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == rule)
        .collect()
}

#[test]
fn a_name_id_is_the_file_name_and_explain_reports_it() {
    let dir = fixture_repo(
        "explain",
        &config(NAME_IDS, ""),
        &[
            ("cmds/done.md", &command("Mark work done")),
            ("cmds/repin.md", &command("Re-pin evidence")),
        ],
    );
    let (_, by_path) = run(&dir, &["explain", "cmds/done.md"]);
    assert_eq!(by_path["record_id"], "CMD-done", "{by_path}");
    let (_, by_id) = run(&dir, &["explain", "CMD-done"]);
    assert_eq!(by_id["path"], "cmds/done.md", "{by_id}");

    let (code, check) = run(&dir, &["check"]);
    assert_eq!(code, Some(0), "{check}");
    assert_eq!(check["examined"]["name_ids"], 2, "{check}");
}

#[test]
fn a_declaration_that_matches_no_name_counts_zero_and_an_undeclared_one_counts_nothing() {
    let dir = fixture_repo(
        "zero",
        &config(NAME_IDS, ""),
        &[("cmds/Done.md", &command("Mark work done"))],
    );
    let (_, check) = run(&dir, &["check"]);
    assert_eq!(check["examined"]["name_ids"], 0, "{check}");
    let off = findings_of(&check, "filename.identity-pattern");
    assert_eq!(off.len(), 1, "{check}");
    let message = off[0]["message"].as_str().unwrap();
    assert!(
        message.contains("name-id grammar") && message.contains("Done.md -> done.md"),
        "{message}"
    );

    let undeclared = fixture_repo("undeclared", &config("", ""), &[]);
    let (_, check) = run(&undeclared, &["check"]);
    assert!(check["examined"].get("name_ids").is_none(), "{check}");
}

#[test]
fn one_name_in_dir_and_extra_dirs_is_a_duplicate_naming_both_paths() {
    let dir = fixture_repo(
        "duplicate",
        &config(NAME_IDS, "    extra_dirs: [more]\n"),
        &[
            ("cmds/done.md", &command("Mark work done")),
            ("more/done.md", &command("Mark work done again")),
        ],
    );
    let (code, check) = run(&dir, &["check"]);
    assert_eq!(code, Some(1), "{check}");
    let found = findings_of(&check, "identity.collision");
    assert_eq!(found.len(), 2, "{check}");
    for f in found {
        let message = f["message"].as_str().unwrap();
        assert!(
            message.contains("CMD-done")
                && message.contains("cmds/done.md")
                && message.contains("more/done.md"),
            "{message}"
        );
    }
}

#[test]
fn a_field_declared_equal_to_the_id_is_a_finding_when_it_differs() {
    let identity = "    identity: {from: name, field: name}\n";
    let dir = fixture_repo(
        "field",
        &config(identity, ""),
        &[
            (
                "cmds/done.md",
                "---\nname: finish\ndescription: Mark work done\n---\n# Done\n",
            ),
            (
                "cmds/repin.md",
                "---\nname: repin\ndescription: Re-pin evidence\n---\n# Repin\n",
            ),
        ],
    );
    let (code, check) = run(&dir, &["check"]);
    assert_eq!(code, Some(1), "{check}");
    let found = findings_of(&check, "filename.title-consistency");
    assert_eq!(found.len(), 1, "{check}");
    assert_eq!(found[0]["file"], "cmds/done.md");
    let message = found[0]["message"].as_str().unwrap();
    assert!(
        message.contains("'name'") && message.contains("'finish'") && message.contains("'done'"),
        "{message}"
    );
}

#[test]
fn a_pointer_and_a_narrative_field_resolve_a_name_id_and_graph_shows_the_edges() {
    let dir = fixture_repo(
        "pointer",
        &config(NAME_IDS, ""),
        &[
            ("cmds/done.md", &command("Mark work done")),
            (
                "docs/adr/ADR-1-commands.md",
                "---\nStatus: Draft\nImplements: CMD-done\nBlocked-on: CMD-done, waiting on its review\n---\n# ADR-1 — Commands\n",
            ),
            (
                "docs/adr/ADR-2-missing.md",
                "---\nStatus: Draft\nImplements: CMD-missing\n---\n# ADR-2 — Missing\n",
            ),
        ],
    );
    let (_, check) = run(&dir, &["check"]);
    let unresolved = findings_of(&check, "pointer.resolution");
    assert_eq!(unresolved.len(), 1, "{check}");
    assert_eq!(unresolved[0]["file"], "docs/adr/ADR-2-missing.md");
    assert!(
        unresolved[0]["message"]
            .as_str()
            .unwrap()
            .contains("CMD-missing"),
        "{check}"
    );

    let (_, graph) = run(&dir, &["graph"]);
    let edges = graph["edges"].as_array().unwrap();
    let edge = |relation: &str, to: &str| {
        edges
            .iter()
            .find(|e| e["from"] == "ADR-1" && e["relation"] == relation && e["to"] == to)
            .unwrap_or_else(|| panic!("no {relation} edge to {to}: {graph}"))
    };
    assert_eq!(edge("Implements", "CMD-done")["dangling"], false);
    assert_eq!(edge("Blocked-on", "CMD-done")["kind"], "narrative");
    assert_eq!(edge("Blocked-on", "CMD-done")["dangling"], false);
}

#[test]
fn without_the_declaration_a_name_shaped_token_is_no_reference() {
    let dir = fixture_repo(
        "no-declaration",
        &config("", ""),
        &[(
            "docs/adr/ADR-1-commands.md",
            "---\nStatus: Draft\nBlocked-on: CMD-done, waiting on its review\n---\n# ADR-1 — Commands\n",
        )],
    );
    let (_, graph) = run(&dir, &["graph"]);
    assert!(
        graph["edges"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["to"] != "CMD-done"),
        "{graph}"
    );
}

#[test]
fn new_takes_a_given_name_or_derives_one_and_assigns_no_number() {
    let identity = "    identity: {from: name, field: name}\n";
    let dir = fixture_repo("new", &config(identity, ""), &[]);

    let (code, given) = run(
        &dir,
        &["new", "command", "Mark work done", "--name", "done"],
    );
    assert_eq!(code, Some(0), "{given}");
    assert_eq!(given["path"], "cmds/done.md");
    assert_eq!(given["display_number"], Value::Null);
    assert_eq!(given["name"]["id"], "done");
    assert_eq!(given["name"]["source"], "given");
    assert!(given["stable_id"].as_str().is_some_and(|s| !s.is_empty()));
    let text = std::fs::read_to_string(dir.join("cmds/done.md")).unwrap();
    assert!(text.contains("name: done\n"), "{text}");
    assert!(text.contains("\n# Mark work done\n"), "{text}");
    assert!(text.contains("Stable-Id:"), "{text}");

    let (code, derived) = run(&dir, &["new", "command", "PDF Tools!"]);
    assert_eq!(code, Some(0), "{derived}");
    assert_eq!(derived["path"], "cmds/pdf-tools.md");
    assert_eq!(derived["name"]["source"], "derived");

    git(&dir, &["add", "-A"]);
    let (_, explain) = run(&dir, &["explain", "CMD-pdf-tools"]);
    assert_eq!(explain["record_id"], "CMD-pdf-tools", "{explain}");
}

#[test]
fn new_refuses_a_taken_name_without_suffixing_and_a_name_outside_the_grammar() {
    let dir = fixture_repo(
        "new-refused",
        &config(NAME_IDS, ""),
        &[("cmds/done.md", &command("Mark work done"))],
    );
    let (code, taken) = run(&dir, &["new", "command", "Done"]);
    assert_eq!(code, Some(2), "{taken}");
    assert!(
        taken["error"].as_str().unwrap().contains("cmds/done.md"),
        "{taken}"
    );
    let argv: Vec<&str> = taken["next_action_argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    assert!(argv.contains(&"--name"), "{taken}");
    assert!(!dir.join("cmds/done-2.md").exists());

    for args in [
        &["new", "command", "x", "--name", "Bad_Name"][..],
        &["new", "command", "x", "--name", "123"][..],
        &["new", "command", "123"][..],
        &["new", "adr", "x", "--name", "done"][..],
    ] {
        let (code, refused) = run(&dir, args);
        assert_eq!(code, Some(2), "{args:?}: {refused}");
    }
}

#[test]
fn a_name_declaration_refuses_a_pattern_and_a_numbered_one_refuses_a_field() {
    for identity in [
        "    identity: {from: name, pattern: '^x$'}\n",
        "    identity: {from: filename, pattern: '^(?P<prefix>CMD)-(?P<number>\\d+)$', field: name}\n",
    ] {
        let dir = fixture_repo("bad-declaration", &config(identity, ""), &[]);
        let (code, report) = run(&dir, &["check"]);
        assert_eq!(code, Some(2), "{identity}: {report}");
        assert!(
            report["error"].as_str().unwrap().contains("identity"),
            "{report}"
        );
    }
}

#[test]
fn name_ids_of_digits_and_hyphens_are_distinct_records_not_one_number() {
    let dir = fixture_repo(
        "digit-names",
        &config(NAME_IDS, ""),
        &[
            ("cmds/2024-01.md", &command("January")),
            ("cmds/2024-1.md", &command("Also January")),
            (
                "docs/adr/ADR-1-january.md",
                "---\nStatus: Draft\nImplements: CMD-2024-01\n---\n# ADR-1 — January\n",
            ),
        ],
    );
    let (code, check) = run(&dir, &["check"]);
    assert_eq!(code, Some(0), "{check}");
    assert!(
        findings_of(&check, "identity.collision").is_empty(),
        "{check}"
    );
    let (_, explain) = run(&dir, &["explain", "CMD-2024-01"]);
    assert_eq!(explain["path"], "cmds/2024-01.md", "{explain}");
    let (_, explain) = run(&dir, &["explain", "CMD-2024-1"]);
    assert_eq!(explain["path"], "cmds/2024-1.md", "{explain}");
}
