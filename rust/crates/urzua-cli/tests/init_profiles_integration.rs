//! `urzua init --types skill` and `--types command` (`MILE-402`, `SPEC-5`): two
//! built-in profiles written out as ordinary `record_types` entries, built from
//! folder layout, name ids and field formats. No engine code names either type,
//! shown by running the same fixture corpus under a renamed type.
//!
//! Verifies: SPEC-5

mod common;

use serde_json::Value;
use std::path::Path;

fn repo(label: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-init-profiles-{label}"));
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.email", "test@example.com"]);
    common::git(&dir, &["config", "user.name", "test"]);
    write(dir.path(), "README.md", "# project\n");
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn write(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let value = serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("not JSON: {e}\n{stdout}"));
    (out.status.code(), value)
}

fn written_config(dir: &Path) -> Value {
    let text = std::fs::read_to_string(dir.join(".urzua/config.yaml")).expect("config written");
    yaml_serde::from_str(&text).expect("config is yaml")
}

#[test]
fn the_skill_profile_writes_a_folder_type_with_name_ids_and_field_formats() {
    let dir = repo("skill-config");
    let (code, report) = run(dir.path(), &["init", "--types", "skill"]);
    assert_eq!(code, Some(0), "{report}");
    let skill = &written_config(dir.path())["record_types"]["skill"];
    assert_eq!(skill["layout"], "folder");
    assert_eq!(skill["entry"], "SKILL.md");
    assert_eq!(skill["identity"]["from"], "name");
    assert_eq!(skill["identity"]["field"], "name");
    assert_eq!(
        skill["required_fields"],
        serde_json::json!(["name", "description"])
    );
    let name = &skill["field_formats"]["name"];
    assert_eq!(name["pattern"], "^[a-z0-9]+(-[a-z0-9]+)*$");
    assert_eq!(name["max_length"], 64);
    let description = &skill["field_formats"]["description"];
    assert_eq!(description["max_length"], 1024);
    assert_eq!(description["forbid_pattern"], "<[A-Za-z/]");
}

#[test]
fn the_command_profile_writes_a_file_type_with_name_ids() {
    let dir = repo("command-config");
    let (code, report) = run(dir.path(), &["init", "--types", "command"]);
    assert_eq!(code, Some(0), "{report}");
    let command = &written_config(dir.path())["record_types"]["command"];
    assert!(
        command.get("layout").is_none_or(|l| l == "file"),
        "{command}"
    );
    assert_eq!(command["identity"]["from"], "name");
    assert_eq!(command["identity"]["field"], "name");
    assert_eq!(
        command["required_fields"],
        serde_json::json!(["description"])
    );
}

#[test]
fn new_takes_the_given_name_for_each_profile() {
    let dir = repo("new");
    run(dir.path(), &["init", "--types", "skill,command"]);
    let (code, skill) = run(
        dir.path(),
        &["new", "skill", "PDF tools", "--name", "pdf-tools"],
    );
    assert_eq!(code, Some(0), "{skill}");
    assert!(dir.path().join("docs/skill/pdf-tools/SKILL.md").is_file());
    let (code, command) = run(
        dir.path(),
        &["new", "command", "Mark work done", "--name", "done"],
    );
    assert_eq!(code, Some(0), "{command}");
    assert!(dir.path().join("docs/command/done.md").is_file());
}

const VALID: &str = "---\nname: pdf\ndescription: Read and fill PDF forms\n---\n# PDF\n\nRun [the script](scripts/run.py).\n";

fn long_name() -> String {
    "a".repeat(65)
}

fn skill_md(name: &str, description: &str, body: &str) -> String {
    format!("---\nname: {name}\ndescription: {description}\n---\n# Skill\n\n{body}\n")
}

/// The written config with its `skill` type renamed to `type_name`.
fn corpus(label: &str, type_name: &str) -> common::TempDir {
    let dir = repo(label);
    run(dir.path(), &["init", "--types", "skill"]);
    let config = std::fs::read_to_string(dir.join(".urzua/config.yaml")).unwrap();
    let renamed = config
        .replace("\n  skill:\n", &format!("\n  {type_name}:\n"))
        .replace("docs/skill", &format!("docs/{type_name}"));
    assert!(renamed.contains(&format!("  {type_name}:")), "{renamed}");
    write(dir.path(), ".urzua/config.yaml", &renamed);
    let root = format!("docs/{type_name}");
    write(dir.path(), &format!("{root}/pdf/SKILL.md"), VALID);
    write(
        dir.path(),
        &format!("{root}/pdf/scripts/run.py"),
        "print()\n",
    );
    let long = long_name();
    write(
        dir.path(),
        &format!("{root}/{long}/SKILL.md"),
        &skill_md(&long, "x", ""),
    );
    write(
        dir.path(),
        &format!("{root}/web/SKILL.md"),
        &skill_md("other", "x", ""),
    );
    write(
        dir.path(),
        &format!("{root}/tagged/SKILL.md"),
        &skill_md("tagged", "Use <b>bold</b> text", ""),
    );
    write(dir.path(), &format!("{root}/bare/notes.md"), "# notes\n");
    write(
        dir.path(),
        &format!("{root}/linked/SKILL.md"),
        &skill_md("linked", "x", "See [it](scripts/gone.py)."),
    );
    common::git(&dir, &["add", "-A"]);
    dir
}

fn files_for(report: &Value, rule: &str) -> Vec<String> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == rule)
        .map(|f| f["file"].as_str().unwrap().to_string())
        .collect()
}

fn check_skill_corpus(type_name: &str) {
    let dir = corpus(&format!("fixture-{type_name}"), type_name);
    let root = format!("docs/{type_name}");
    let (_, report) = run(dir.path(), &["check"]);

    let long = files_for(&report, "field.value-format");
    assert!(
        long.iter().any(|f| f.contains(&long_name())),
        "name over 64: {report}"
    );
    assert!(
        long.iter().any(|f| f.contains("tagged")),
        "description with a tag: {report}"
    );
    assert_eq!(long.len(), 2, "{long:?}");
    let differs = files_for(&report, "filename.title-consistency");
    assert!(
        differs.iter().any(|f| f.contains("web")),
        "name differing from its folder: {report}"
    );
    let missing_entry = files_for(&report, "folder.entry-missing");
    assert!(
        missing_entry.iter().any(|f| f.contains("bare")),
        "folder without SKILL.md: {report}"
    );
    let missing = files_for(&report, "folder.attachment-missing");
    assert!(
        missing.iter().any(|f| f.contains("linked")),
        "missing attachment: {report}"
    );

    for rule in [
        "field.value-format",
        "filename.title-consistency",
        "folder.entry-missing",
        "folder.attachment-missing",
    ] {
        for file in files_for(&report, rule) {
            assert!(
                !file.contains(&format!("{root}/pdf/")),
                "the valid skill drew {rule}: {report}"
            );
        }
    }
    assert!(
        report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| !f["file"].as_str().unwrap_or("").contains("/pdf/")),
        "the valid skill drew a finding: {report}"
    );
}

#[test]
fn a_skill_corpus_reports_each_violation_and_passes_a_valid_skill() {
    check_skill_corpus("skill");
}

#[test]
fn the_same_corpus_under_a_renamed_type_reports_the_same() {
    check_skill_corpus("agent-skill");
}
