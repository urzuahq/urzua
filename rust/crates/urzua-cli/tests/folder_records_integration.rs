//! `layout: folder` with `entry:` (`ADR-111`, `MILE-380`): a record type whose
//! records are folders, read from their entry file, every other file in the
//! folder an attachment. Runs the real binary over fixture repositories with a
//! hand-written configuration; no code names the type.

mod common;

use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git should run");
    assert!(status.success(), "git {args:?} failed");
}

fn fixture_repo(name: &str, config: &str, files: &[(&str, &str)]) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-cli-folder-records-{name}"));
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
    run_with_stdin(dir, args, None)
}

fn run_with_stdin(dir: &Path, args: &[&str], stdin: Option<&str>) -> (Option<i32>, Value) {
    let mut child = common::urzua()
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("urzua binary should run");
    {
        use std::io::Write;
        let mut pipe = child.stdin.take().unwrap();
        if let Some(text) = stdin {
            pipe.write_all(text.as_bytes()).unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    let json = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: stdout {} stderr {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code(), json)
}

const RULES: &str = "rules: {identity.collision: error, pointer.resolution: error, filename.title-consistency: error, filename.identity-pattern: error, type.record-outside-declared-dir: error}\n";

/// A `skill` type read from `SKILL.md` folders under `skills`, with `extra`
/// keys spliced in, and an `adr` type whose `Implements` and `Blocked-on`
/// can name a skill.
fn config(extra: &str) -> String {
    format!(
        "schema_version: 2\n{RULES}record_types:\n  skill:\n    dir: skills\n    prefix: SK\n    layout: folder\n    entry: SKILL.md\n{extra}    required_fields: [description]\n    known_fields: [description, name, Stable-Id]\n    pointer_fields: []\n    narrative_fields: []\n  adr:\n    dir: docs/adr\n    prefix: ADR\n    required_fields: [Status]\n    known_fields: [Status, Implements, Blocked-on, Stable-Id]\n    pointer_fields: [Implements]\n    narrative_fields: [Blocked-on]\n"
    )
}

const NAME_IDS: &str = "    identity: {from: name, field: name}\n";
const RECURSIVE_NAME_IDS: &str = "    recursive: true\n    identity: {from: name, field: name}\n";

fn skill(name: &str, body: &str) -> String {
    format!("---\nname: {name}\ndescription: A skill\n---\n# Skill\n\n{body}\n")
}

fn findings_of<'a>(report: &'a Value, rule: &str) -> Vec<&'a Value> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == rule)
        .collect()
}

fn messages(report: &Value, rule: &str) -> Vec<String> {
    findings_of(report, rule)
        .iter()
        .map(|f| format!("{} {}", f["file"].as_str().unwrap(), f["message"]))
        .collect()
}

fn population(report: &Value, rule: &str) -> Value {
    report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["rule"] == rule)
        .unwrap_or_else(|| panic!("{rule} not executed: {report}"))["population"]
        .clone()
}

#[test]
fn a_folder_holding_the_entry_file_is_one_record_with_the_folder_name_as_its_id() {
    let dir = fixture_repo(
        "explain",
        &config(RECURSIVE_NAME_IDS),
        &[
            ("skills/pdf/SKILL.md", &skill("pdf", "")),
            ("skills/team/web/SKILL.md", &skill("web", "")),
        ],
    );
    let (_, by_path) = run(&dir, &["explain", "skills/team/web/SKILL.md"]);
    assert_eq!(by_path["record_id"], "SK-web", "{by_path}");
    let (_, by_id) = run(&dir, &["explain", "SK-pdf"]);
    assert_eq!(by_id["path"], "skills/pdf/SKILL.md", "{by_id}");
    let (code, report) = run(&dir, &["check"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["examined"]["name_ids"], 2, "{report}");
    assert_eq!(report["examined"]["attachments"], 0, "{report}");
}

#[test]
fn a_numbered_folder_record_keeps_its_number_and_resolves_from_a_pointer() {
    let dir = fixture_repo(
        "numbered",
        &config(""),
        &[
            ("skills/SK-7-pdf/SKILL.md", &skill("pdf", "")),
            (
                "docs/adr/ADR-1-use-it.md",
                "---\nStatus: Draft\nImplements: SK-7\nBlocked-on: SK-8 is not written\n---\n# 1 — Use it\n",
            ),
        ],
    );
    let (_, explained) = run(&dir, &["explain", "SK-7"]);
    assert_eq!(explained["path"], "skills/SK-7-pdf/SKILL.md", "{explained}");
    let (_, report) = run(&dir, &["check"]);
    assert_eq!(
        messages(&report, "pointer.resolution").len(),
        1,
        "only SK-8 dangles: {report}"
    );
    assert!(messages(&report, "pointer.resolution")[0].contains("SK-8"));
    let (_, graph) = run(&dir, &["graph"]);
    let edge = graph["edges"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["relation"] == "Implements")
        .unwrap_or_else(|| panic!("{graph}"));
    assert_eq!(
        (&edge["from"], &edge["to"]),
        (&"ADR-1".into(), &"SK-7".into())
    );
    assert_eq!(edge["dangling"], false, "{graph}");
}

#[test]
fn pointer_and_narrative_fields_name_a_name_id_folder_record_and_graph_shows_the_edge() {
    let dir = fixture_repo(
        "pointers",
        &config(NAME_IDS),
        &[
            ("skills/pdf/SKILL.md", &skill("pdf", "")),
            (
                "docs/adr/ADR-1-use-it.md",
                "---\nStatus: Draft\nImplements: SK-pdf\nBlocked-on: SK-gone, not yet written\n---\n# 1 — Use it\n",
            ),
        ],
    );
    let (_, report) = run(&dir, &["check"]);
    let dangling = messages(&report, "pointer.resolution");
    assert_eq!(dangling.len(), 1, "{report}");
    assert!(dangling[0].contains("SK-gone"), "{dangling:?}");
    let (_, graph) = run(&dir, &["graph"]);
    let edges: Vec<(String, String, bool)> = graph["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["relation"].as_str().unwrap().to_string(),
                e["to"].as_str().unwrap().to_string(),
                e["dangling"].as_bool().unwrap(),
            )
        })
        .collect();
    assert!(
        edges.contains(&("Implements".into(), "SK-pdf".into(), false)),
        "{graph}"
    );
}

#[test]
fn a_folder_lacking_the_entry_file_is_a_finding_naming_the_folder() {
    let dir = fixture_repo(
        "entry-missing",
        &config(RECURSIVE_NAME_IDS),
        &[
            ("skills/pdf/SKILL.md", &skill("pdf", "[x](scripts/run.py)")),
            ("skills/pdf/scripts/run.py", "print(1)\n"),
            ("skills/team/web/SKILL.md", &skill("web", "")),
            ("skills/team/draft/notes.txt", "no entry\n"),
        ],
    );
    let (code, report) = run(&dir, &["check"]);
    assert_eq!(code, Some(1), "{report}");
    let found = findings_of(&report, "folder.entry-missing");
    assert_eq!(found.len(), 1, "{report}");
    assert_eq!(found[0]["file"], "skills/team/draft");
    assert!(
        found[0]["message"]
            .as_str()
            .unwrap()
            .contains("without the entry file `SKILL.md`"),
        "{report}"
    );
    // The record folders, the folder lacking the entry and `skills` itself are
    // examined; the grouping folder `team` and the record's `scripts` are not.
    assert_eq!(population(&report, "folder.entry-missing")["examined"], 4);
}

#[test]
fn a_non_recursive_folder_type_reports_a_folder_lacking_the_entry_file() {
    let dir = fixture_repo(
        "entry-missing-flat",
        &config(NAME_IDS),
        &[
            ("skills/pdf/SKILL.md", &skill("pdf", "")),
            ("skills/old/sub/readme.md", "# not a record\n"),
        ],
    );
    let (_, report) = run(&dir, &["check"]);
    let found = findings_of(&report, "folder.entry-missing");
    assert_eq!(found.len(), 1, "{report}");
    assert_eq!(found[0]["file"], "skills/old");
}

#[test]
fn two_folders_with_one_name_in_one_type_are_a_duplicate_finding() {
    let dir = fixture_repo(
        "duplicate",
        &config(RECURSIVE_NAME_IDS),
        &[
            ("skills/a/pdf/SKILL.md", &skill("pdf", "")),
            ("skills/b/pdf/SKILL.md", &skill("pdf", "")),
        ],
    );
    let (_, report) = run(&dir, &["check"]);
    let found = messages(&report, "identity.collision");
    assert!(!found.is_empty(), "{report}");
    let all = found.join(" ");
    assert!(
        all.contains("skills/a/pdf/SKILL.md") && all.contains("skills/b/pdf/SKILL.md"),
        "{all}"
    );
}

#[test]
fn a_field_that_must_equal_the_id_is_judged_against_the_folder_name() {
    let dir = fixture_repo(
        "id-field",
        &config(NAME_IDS),
        &[
            ("skills/pdf/SKILL.md", &skill("pdf", "")),
            ("skills/web/SKILL.md", &skill("webx", "")),
        ],
    );
    let (_, report) = run(&dir, &["check"]);
    let found = findings_of(&report, "filename.title-consistency");
    assert_eq!(found.len(), 1, "{report}");
    assert_eq!(found[0]["file"], "skills/web/SKILL.md");
    let message = found[0]["message"].as_str().unwrap();
    assert!(
        message.contains("field 'name' is 'webx'") && message.contains("folder name 'web'"),
        "{message}"
    );
}

#[test]
fn a_link_to_a_missing_attachment_and_an_unlinked_attachment_are_findings() {
    let body = "Run [it](scripts/run.py), read [the reference](reference.md), \
                see [examples](examples/) and [gone](./scripts/gone.py).\n\n\
                ```\n[fenced](fenced.md)\n```\n[web](https://example.com/x.md)";
    let dir = fixture_repo(
        "attachments",
        &config(NAME_IDS),
        &[
            ("skills/pdf/SKILL.md", &skill("pdf", body)),
            ("skills/pdf/scripts/run.py", "print(1)\n"),
            ("skills/pdf/reference.md", "See [forms](forms.md).\n"),
            ("skills/pdf/forms.md", "# Forms\n"),
            ("skills/pdf/examples/one.txt", "1\n"),
            ("skills/pdf/orphan.txt", "left over\n"),
        ],
    );
    let (code, report) = run(&dir, &["check"]);
    assert_eq!(code, Some(1), "{report}");
    let missing = messages(&report, "folder.attachment-missing");
    assert_eq!(missing.len(), 1, "{report}");
    assert!(
        missing[0].starts_with("skills/pdf/SKILL.md") && missing[0].contains("`scripts/gone.py`"),
        "{missing:?}"
    );
    let unreferenced = messages(&report, "folder.attachment-unreferenced");
    assert_eq!(
        unreferenced.len(),
        1,
        "forms.md is linked from reference.md: {report}"
    );
    assert!(unreferenced[0].contains("`orphan.txt`"), "{unreferenced:?}");
    assert_eq!(report["examined"]["attachments"], 5, "{report}");
    assert_eq!(
        population(&report, "folder.attachment-unreferenced")["examined"],
        5
    );
}

#[test]
fn an_attachment_named_outside_a_link_is_referenced_and_a_path_template_is_not_read() {
    let body = "Run `scripts/check.sh` first.\n\n```\npython tools/fmt.py\n```\n\
                Load [the job](${SKILL_DIR}/jobs/scan.md).";
    let dir = fixture_repo(
        "mentions",
        &config(NAME_IDS),
        &[
            ("skills/pdf/SKILL.md", &skill("pdf", body)),
            ("skills/pdf/scripts/check.sh", "true\n"),
            ("skills/pdf/tools/fmt.py", "pass\n"),
            ("skills/pdf/LICENSE.txt", "MIT\n"),
        ],
    );
    let (_, report) = run(&dir, &["check"]);
    assert!(
        findings_of(&report, "folder.attachment-missing").is_empty(),
        "a `$` template names no folder path: {report}"
    );
    let unreferenced = messages(&report, "folder.attachment-unreferenced");
    assert_eq!(unreferenced.len(), 1, "{report}");
    assert!(
        unreferenced[0].contains("`LICENSE.txt`"),
        "{unreferenced:?}"
    );
}

#[test]
fn a_cited_path_in_a_folder_record_resolves_relative_to_its_folder() {
    let rules = "rules: {citation.path-exists: {level: error, reference_sections: [References]}}\n";
    let with_citations = config(NAME_IDS).replacen(
        "schema_version: 2\n",
        &format!("schema_version: 2\n{rules}"),
        1,
    );
    let with_citations = with_citations.replacen(RULES, "", 1);
    let body = "## References\n\n`scripts/run.py` and `scripts/gone.py`";
    let dir = fixture_repo(
        "citation",
        &with_citations,
        &[
            ("skills/pdf/SKILL.md", &skill("pdf", body)),
            ("skills/pdf/scripts/run.py", "print(1)\n"),
        ],
    );
    let (_, report) = run(&dir, &["check"]);
    let cited = messages(&report, "citation.path-exists");
    assert_eq!(cited.len(), 1, "{report}");
    assert!(cited[0].contains("scripts/gone.py"), "{cited:?}");
}

#[test]
fn urzua_new_writes_the_entry_file_inside_a_new_folder() {
    let dir = fixture_repo(
        "new",
        &config(NAME_IDS),
        &[("skills/pdf/SKILL.md", &skill("pdf", ""))],
    );
    let (code, report) = run(&dir, &["new", "skill", "Web tools", "--name", "web"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["path"], "skills/web/SKILL.md", "{report}");
    let written = std::fs::read_to_string(dir.join("skills/web/SKILL.md")).unwrap();
    assert!(written.contains("name: web"), "{written}");
    let (code, refused) = run(&dir, &["new", "skill", "Again", "--name", "pdf"]);
    assert_eq!(code, Some(2), "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("skills/pdf/SKILL.md"),
        "{refused}"
    );
}

#[test]
fn urzua_new_numbers_a_folder_record_past_the_numbered_folders() {
    let dir = fixture_repo(
        "new-numbered",
        &config(""),
        &[("skills/SK-3-pdf/SKILL.md", &skill("pdf", ""))],
    );
    let (code, report) = run(&dir, &["new", "skill", "Web tools"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["display_number"], 4, "{report}");
    let path = report["path"].as_str().unwrap();
    assert!(
        path.starts_with("skills/SK-4-") && path.ends_with("/SKILL.md"),
        "{path}"
    );
    assert!(dir.join(path).is_file());
}

#[test]
fn urzua_new_numbers_past_an_untracked_folder_and_one_on_another_branch() {
    let dir = fixture_repo(
        "new-claims",
        &config(""),
        &[("skills/SK-3-pdf/SKILL.md", &skill("pdf", ""))],
    );
    std::fs::create_dir_all(dir.join("skills/SK-5-draft")).unwrap();
    std::fs::write(dir.join("skills/SK-5-draft/SKILL.md"), skill("draft", "")).unwrap();
    let (_, report) = run(&dir, &["new", "skill", "Web tools"]);
    assert_eq!(
        report["display_number"], 6,
        "the untracked SK-5 folder: {report}"
    );

    let dir = fixture_repo(
        "new-branch",
        &config(""),
        &[("skills/SK-3-pdf/SKILL.md", &skill("pdf", ""))],
    );
    git(&dir, &["checkout", "-q", "-b", "other"]);
    std::fs::create_dir_all(dir.join("skills/SK-8-web")).unwrap();
    std::fs::write(dir.join("skills/SK-8-web/SKILL.md"), skill("web", "")).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "other"]);
    git(&dir, &["checkout", "-q", "-"]);
    let (_, report) = run(&dir, &["new", "skill", "Web tools"]);
    assert_eq!(
        report["display_number"], 9,
        "SK-8 on another branch: {report}"
    );
}

#[test]
fn the_editor_hook_judges_a_folder_records_entry_file() {
    let dir = fixture_repo(
        "stdin",
        &config(NAME_IDS),
        &[("skills/pdf/SKILL.md", &skill("pdf", ""))],
    );
    let (_, report) = run_with_stdin(
        &dir,
        &["check", "--stdin-path", "skills/pdf/SKILL.md"],
        Some(&skill("pdfx", "")),
    );
    assert_eq!(report["files_examined"], 1, "{report}");
    assert_eq!(
        findings_of(&report, "filename.title-consistency").len(),
        1,
        "{report}"
    );
}

#[test]
fn a_folder_type_needs_an_entry_and_an_entry_needs_a_folder_layout() {
    let no_entry = config("").replace("    entry: SKILL.md\n", "");
    let dir = fixture_repo("no-entry", &no_entry, &[]);
    let (code, report) = run(&dir, &["check"]);
    assert_eq!(code, Some(2), "{report}");
    assert!(
        report["error"]
            .as_str()
            .unwrap()
            .contains("without `entry`"),
        "{report}"
    );
    let no_layout = config("").replace("    layout: folder\n", "");
    let dir = fixture_repo("no-layout", &no_layout, &[]);
    let (code, report) = run(&dir, &["check"]);
    assert_eq!(code, Some(2), "{report}");
    assert!(
        report["error"]
            .as_str()
            .unwrap()
            .contains("read only with `layout: folder`"),
        "{report}"
    );
}

#[test]
fn a_configuration_without_a_folder_type_reports_no_attachments_and_leaves_the_rules_off() {
    let file_config = config("").replace("    layout: folder\n    entry: SKILL.md\n", "");
    let dir = fixture_repo(
        "file-layout",
        &file_config,
        &[("skills/SK-1-pdf.md", &skill("pdf", "[x](missing.py)"))],
    );
    let (_, report) = run(&dir, &["check"]);
    assert!(report["examined"].get("attachments").is_none(), "{report}");
    for rule in [
        "folder.entry-missing",
        "folder.attachment-missing",
        "folder.attachment-unreferenced",
    ] {
        let executed = report["rules_executed"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["rule"] == rule)
            .unwrap_or_else(|| panic!("{rule}: {report}"));
        assert_eq!(executed["status"], "not-enabled", "{rule}: {report}");
    }
}

fn harness_record(dir: &Path, args: &[&str]) -> String {
    let out = common::urzua()
        .args(["harness", "record"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn two_folder_records_drafted_together_each_keep_their_own_scaffold() {
    let dir = fixture_repo(
        "draft-two",
        &config(""),
        &[("skills/SK-1-pdf/SKILL.md", &skill("pdf", ""))],
    );
    harness_record(&dir, &["new", "skill", "Alpha"]);
    harness_record(&dir, &["new", "skill", "Beta"]);
    let alpha = "./skills/SK-2-alpha/SKILL.md".to_string();
    let beta = dir
        .join("skills/SK-3-beta/SKILL.md")
        .to_string_lossy()
        .into_owned();
    for path in [alpha, beta] {
        assert!(Path::new(&dir.join(&path)).is_file(), "{path}");
        let stderr = harness_record(&dir, &["finish", &path]);
        assert!(
            !stderr.contains("was changed") && !stderr.contains("was not scaffolded"),
            "{path}: {stderr}"
        );
    }
    let staged = Command::new("git")
        .args(["diff", "--cached", "--name-only"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let staged = String::from_utf8_lossy(&staged.stdout);
    for path in ["skills/SK-2-alpha/SKILL.md", "skills/SK-3-beta/SKILL.md"] {
        assert!(staged.contains(path), "{path} not staged: {staged}");
    }
}

#[test]
fn a_file_or_symlinked_folder_directly_in_the_directory_is_a_finding_naming_it() {
    let dir = fixture_repo(
        "loose",
        &config("    exclude_files: [README.md]\n"),
        &[
            ("skills/SK-1-pdf/SKILL.md", &skill("pdf", "")),
            ("skills/SKILL.md", &skill("stray", "")),
            ("skills/README.md", "# Skills\n"),
            ("elsewhere/SK-2-web/SKILL.md", &skill("web", "")),
        ],
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("../elsewhere/SK-2-web", dir.join("skills/SK-2-web")).unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "link"]);
    }
    let (_, report) = run(&dir, &["check"]);
    let found = messages(&report, "folder.entry-missing");
    let named = |path: &str| found.iter().any(|m| m.contains(&format!("`{path}`")));
    assert!(named("skills/SKILL.md"), "{report}");
    #[cfg(unix)]
    assert!(named("skills/SK-2-web"), "{report}");
    assert!(!named("skills/README.md"), "{report}");
    assert_eq!(found.len(), if cfg!(unix) { 2 } else { 1 }, "{report}");
}
