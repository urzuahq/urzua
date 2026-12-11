//! A tracked record file that is a symlink resolving outside the repository, or
//! outside its record type's directory, is refused by every corpus command
//! (ADR-89 amendment, 2026-11-14; SPEC-2 `identity.record-symlink-escapes`).
//! The reviewer's two-PR attack is reproduced end to end: the first PR moves a
//! decision record out of the governed tree and leaves a symlink in its place,
//! the second flips the moved copy to `Accepted`, which no gate on the governed
//! path would otherwise see.

mod common;

use std::path::Path;
use std::process::Command;

const RULE: &str = "identity.record-symlink-escapes";
const PROPOSED: &str = "---\nStatus: Proposed\n---\n# ADR-1: T\n\nprose\n";
const ACCEPTED: &str = "---\nStatus: Accepted\n---\n# ADR-1: T\n\nprose\n";
const PATH_1: &str = "docs/adr/ADR-1-a.md";

/// No `identity.record-symlink-escapes` entry under `rules:`: the refusal is on
/// for every configuration.
const CONFIG: &str = "schema_version: 2\noverride_log: .urzua/override-log.md\nrules:\n  diff.decider-required: error\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    statuses:\n      values: [Proposed, Accepted, Rejected]\nauthority:\n  deciders:\n    maintainers: {logins: [Alice]}\n  gates:\n    - {type: adr, to: [Accepted, Rejected], by: maintainers}\n";

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git should run");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn fixture(name: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-symlink-escape-{name}"));
    for d in ["docs/adr", ".urzua", "notes"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    std::fs::write(dir.join(PATH_1), PROPOSED).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    git(&dir, &["tag", "base"]);
    dir
}

fn run(dir: &Path, args: &[&str]) -> (i32, serde_json::Value, String) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let json = serde_json::from_str(&stdout).unwrap_or(serde_json::Value::Null);
    (out.status.code().unwrap_or(-1), json, stdout)
}

fn escapes(report: &serde_json::Value) -> Vec<&serde_json::Value> {
    report["findings"]
        .as_array()
        .map(|f| f.iter().filter(|f| f["rule"] == RULE).collect())
        .unwrap_or_default()
}

fn commit_all(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
}

fn actors(dir: &Path, login: &str) -> String {
    let path = dir.join("actors.json");
    std::fs::write(
        &path,
        serde_json::json!({"schema": 1, "pr_author": login, "approvers": []}).to_string(),
    )
    .unwrap();
    path.to_string_lossy().to_string()
}

/// Moves the record out of the governed tree and leaves a symlink in its place.
fn move_out_and_link(dir: &Path) {
    git(dir, &["mv", PATH_1, "notes/x.md"]);
    std::os::unix::fs::symlink("../../notes/x.md", dir.join(PATH_1)).unwrap();
}

#[test]
fn a_record_symlinked_outside_the_repository_is_a_blocking_finding_naming_the_file() {
    let dir = fixture("outside");
    let secret = common::TempFile::new("urzua-symlink-secret");
    std::fs::write(
        &secret,
        "---\nStatus: Accepted\n---\n# 9: secret contents\n",
    )
    .unwrap();
    std::os::unix::fs::symlink(&secret, dir.join("docs/adr/ADR-9-link.md")).unwrap();
    commit_all(&dir, "link");
    let (code, report, stdout) = run(&dir, &["check"]);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr/ADR-9-link.md");
    assert_eq!(found[0]["severity"], "error");
    assert_eq!(code, 1, "{stdout}");
    assert_eq!(report["blocking"], true, "{stdout}");
    assert!(!stdout.contains("secret contents"), "{stdout}");
}

#[test]
fn a_record_symlinked_inside_the_repository_but_outside_its_type_directory_is_refused() {
    let dir = fixture("outside-tree");
    std::fs::write(dir.join("notes/y.md"), PROPOSED).unwrap();
    std::os::unix::fs::symlink("../../notes/y.md", dir.join("docs/adr/ADR-2-b.md")).unwrap();
    commit_all(&dir, "link");
    let (code, report, stdout) = run(&dir, &["check"]);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr/ADR-2-b.md");
    assert_eq!(code, 1, "{stdout}");
}

#[test]
fn a_symlink_to_a_sibling_record_in_the_same_directory_is_refused_too() {
    // Aliases have no use a record needs, and a link to a file no type governs
    // is the same attack (see the same-directory test below).
    let dir = fixture("inside-tree");
    std::os::unix::fs::symlink("ADR-1-a.md", dir.join("docs/adr/ADR-3-alias.md")).unwrap();
    commit_all(&dir, "alias");
    let (code, report, stdout) = run(&dir, &["check"]);
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(escapes(&report)[0]["file"], "docs/adr/ADR-3-alias.md");
    assert_eq!(code, 1, "{stdout}");
}

#[test]
fn a_configuration_may_set_the_level_or_turn_the_refusal_off() {
    let dir = fixture("levels");
    std::fs::write(dir.join("notes/y.md"), PROPOSED).unwrap();
    std::os::unix::fs::symlink("../../notes/y.md", dir.join("docs/adr/ADR-2-b.md")).unwrap();
    commit_all(&dir, "link");
    let with = |rule: &str| {
        let config = CONFIG.replace("rules:\n", &format!("rules:\n  {RULE}: {rule}\n"));
        std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    };
    // A declared `warn` still reports the link and no longer blocks.
    with("warn");
    let (_, report, stdout) = run(&dir, &["check"]);
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(escapes(&report)[0]["severity"], "warning", "{stdout}");
    assert_eq!(report["blocking"], false, "{stdout}");
    // `off` reads the record through the link, as before, and reports nothing: the
    // risk the repository accepts (SPEC-2).
    with("off");
    let (_, report, stdout) = run(&dir, &["check"]);
    assert!(escapes(&report).is_empty(), "{stdout}");
    assert_eq!(report["blocking"], false, "{stdout}");
    let notices = report["notices"].as_array().cloned().unwrap_or_default();
    assert!(
        notices
            .iter()
            .any(|n| n["subject"] == RULE && n["severity"] == "warning"),
        "turning the refusal off is announced: {stdout}"
    );
    let (code, _, stdout) = run(&dir, &["graph"]);
    assert_eq!(code, 0, "{stdout}");
    // A selection does not bring it back once it is off.
    let (_, report, stdout) = run(&dir, &["check", "--rules", "diff.decider-required"]);
    assert!(escapes(&report).is_empty(), "{stdout}");
}

#[test]
fn every_other_corpus_command_refuses_the_escaping_record_naming_it() {
    let dir = fixture("commands");
    let secret = common::TempFile::new("urzua-symlink-secret-cmds");
    std::fs::write(
        &secret,
        "---\nStatus: Accepted\n---\n# 9: secret contents\n",
    )
    .unwrap();
    std::os::unix::fs::symlink(&secret, dir.join("docs/adr/ADR-9-link.md")).unwrap();
    commit_all(&dir, "link");
    for args in [
        &["graph"][..],
        &["export", "--format", "json"][..],
        &["fix"][..],
        &["explain", "docs/adr/ADR-1-a.md"][..],
        &["migrate", "ids"][..],
    ] {
        let (code, _, stdout) = run(&dir, args);
        assert_eq!(code, 2, "{args:?}: {stdout}");
        assert!(
            stdout.contains("docs/adr/ADR-9-link.md")
                && stdout.contains("regular file at its own path"),
            "{args:?}: {stdout}"
        );
        assert!(!stdout.contains("secret contents"), "{args:?}: {stdout}");
    }
}

#[test]
fn audit_is_check_and_reports_the_finding_too() {
    let dir = fixture("audit");
    std::fs::write(dir.join("notes/y.md"), PROPOSED).unwrap();
    std::os::unix::fs::symlink("../../notes/y.md", dir.join("docs/adr/ADR-2-b.md")).unwrap();
    commit_all(&dir, "link");
    let (code, report, stdout) = run(&dir, &["audit"]);
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(code, 1, "{stdout}");
}

#[test]
fn the_refusal_runs_under_every_rules_selection_and_is_listed_in_a_narrowed_run() {
    let dir = fixture("selection");
    std::fs::write(dir.join("notes/y.md"), PROPOSED).unwrap();
    std::os::unix::fs::symlink("../../notes/y.md", dir.join("docs/adr/ADR-2-b.md")).unwrap();
    commit_all(&dir, "link");
    let (code, report, stdout) = run(&dir, &["check", "--rules", "diff.decider-required"]);
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(code, 1, "{stdout}");
    let ran: Vec<&str> = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["rule"].as_str())
        .collect();
    assert!(ran.contains(&RULE), "{ran:?}");
    // Naming it needs no declaration either.
    let (_, report, stdout) = run(&dir, &["check", "--rules", RULE]);
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
}

/// The review's bypass: the target sits in the same directory under a name no
/// type governs, so a target-directory test passed it.
fn alias_step_one(dir: &Path) {
    git(dir, &["mv", PATH_1, "docs/adr/draft.txt"]);
    std::os::unix::fs::symlink("draft.txt", dir.join(PATH_1)).unwrap();
    commit_all(dir, "pr1");
}

#[test]
fn the_same_directory_alias_attack_is_blocked_at_both_steps_on_base_and_whole_runs() {
    let dir = fixture("alias-attack");
    let mallory = actors(&dir, "mallory");

    alias_step_one(&dir);
    let (code, report, stdout) = run(&dir, &["check", "--base", "base", "--actors", &mallory]);
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(escapes(&report)[0]["file"], PATH_1);
    assert_eq!(code, 1, "PR 1 must block (--base): {stdout}");
    let (code, report, stdout) = run(&dir, &["check"]);
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(code, 1, "PR 1 must block (whole corpus): {stdout}");
    git(&dir, &["tag", "after-pr1"]);

    std::fs::write(dir.join("docs/adr/draft.txt"), ACCEPTED).unwrap();
    commit_all(&dir, "pr2");
    let (code, report, stdout) = run(
        &dir,
        &["check", "--base", "after-pr1", "--actors", &mallory],
    );
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(code, 1, "PR 2 must block (--base): {stdout}");
    let (code, report, stdout) = run(&dir, &["check"]);
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(code, 1, "PR 2 must block (whole corpus): {stdout}");
}

#[test]
fn the_two_pr_symlink_attack_is_blocked_at_both_steps() {
    let dir = fixture("attack");
    let mallory = actors(&dir, "mallory");

    // PR 1: the record leaves the governed tree and a symlink stands in for it.
    move_out_and_link(&dir);
    commit_all(&dir, "pr1");
    let (code, report, stdout) = run(&dir, &["check", "--base", "base", "--actors", &mallory]);
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(escapes(&report)[0]["file"], PATH_1);
    assert_eq!(code, 1, "PR 1 must block: {stdout}");
    git(&dir, &["tag", "after-pr1"]);

    // PR 2 (had PR 1 merged): the moved copy becomes Accepted by a non-decider.
    std::fs::write(dir.join("notes/x.md"), ACCEPTED).unwrap();
    commit_all(&dir, "pr2");
    let (code, report, stdout) = run(
        &dir,
        &["check", "--base", "after-pr1", "--actors", &mallory],
    );
    assert_eq!(escapes(&report).len(), 1, "{stdout}");
    assert_eq!(code, 1, "PR 2 must block: {stdout}");
}

#[test]
fn an_honest_move_with_no_symlink_left_behind_is_not_refused() {
    let dir = fixture("honest-move");
    git(&dir, &["rm", "-q", PATH_1]);
    std::fs::write(dir.join("notes/x.md"), PROPOSED).unwrap();
    commit_all(&dir, "move");
    let (_, report, stdout) = run(&dir, &["check"]);
    assert!(escapes(&report).is_empty(), "{stdout}");
}

#[test]
fn an_absent_key_means_the_refusal_is_on_at_error_with_no_off_notice() {
    let dir = fixture("absent-key");
    assert!(!CONFIG.contains(RULE));
    std::os::unix::fs::symlink("draft.txt", dir.join("docs/adr/ADR-12-x.md")).unwrap();
    std::fs::write(dir.join("docs/adr/draft.txt"), ACCEPTED).unwrap();
    commit_all(&dir, "alias to a non-record");
    let (code, report, stdout) = run(&dir, &["check"]);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr/ADR-12-x.md");
    assert_eq!(found[0]["severity"], "error", "{stdout}");
    assert_eq!(code, 1, "{stdout}");
    let notices = report["notices"].as_array().cloned().unwrap_or_default();
    assert!(!notices.iter().any(|n| n["subject"] == RULE), "{stdout}");
}

#[test]
fn a_chain_of_symlinks_ending_at_a_real_record_is_refused_at_every_link() {
    let dir = fixture("chain");
    std::os::unix::fs::symlink("ADR-1-a.md", dir.join("docs/adr/ADR-3-b.md")).unwrap();
    std::os::unix::fs::symlink("ADR-3-b.md", dir.join("docs/adr/ADR-4-c.md")).unwrap();
    std::os::unix::fs::symlink("draft.txt", dir.join("docs/adr/ADR-5-d.md")).unwrap();
    std::os::unix::fs::symlink("ADR-5-d.md", dir.join("docs/adr/ADR-6-e.md")).unwrap();
    std::fs::write(dir.join("docs/adr/draft.txt"), PROPOSED).unwrap();
    commit_all(&dir, "chains");
    let (code, report, stdout) = run(&dir, &["check"]);
    let mut files: Vec<&str> = escapes(&report)
        .iter()
        .filter_map(|f| f["file"].as_str())
        .collect();
    files.sort_unstable();
    assert_eq!(
        files,
        [
            "docs/adr/ADR-3-b.md",
            "docs/adr/ADR-4-c.md",
            "docs/adr/ADR-5-d.md",
            "docs/adr/ADR-6-e.md"
        ],
        "{stdout}"
    );
    assert_eq!(code, 1, "{stdout}");
}

/// Replaces the type directory, or the directory above it, with a link to a
/// copy elsewhere in the repository.
fn link_directory(dir: &Path, linked: &str, target: &str, link_text: &str) {
    git(dir, &["mv", linked, target]);
    std::os::unix::fs::symlink(link_text, dir.join(linked)).unwrap();
    commit_all(dir, "link the directory");
}

#[test]
fn a_symlinked_type_directory_is_a_blocking_finding_naming_it() {
    let dir = fixture("type-dir");
    link_directory(&dir, "docs/adr", "notes/adr", "../notes/adr");
    let (code, report, stdout) = run(&dir, &["check"]);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr", "{stdout}");
    assert_eq!(found[0]["severity"], "error", "{stdout}");
    assert!(
        found[0]["message"].as_str().unwrap().contains("notes/adr"),
        "{stdout}"
    );
    assert_eq!(code, 1, "{stdout}");
    let (code, _, stdout) = run(&dir, &["graph"]);
    assert_eq!(code, 2, "{stdout}");
    assert!(stdout.contains("docs/adr"), "{stdout}");
}

#[test]
fn a_symlinked_parent_of_a_type_directory_is_a_blocking_finding_naming_it() {
    let dir = fixture("parent-dir");
    link_directory(&dir, "docs", "elsewhere", "elsewhere");
    for args in [&["check"][..], &["check", "--base", "base"][..]] {
        let (code, report, stdout) = run(&dir, args);
        let found = escapes(&report);
        assert_eq!(found.len(), 1, "{args:?}: {stdout}");
        assert_eq!(found[0]["file"], "docs", "{args:?}: {stdout}");
        assert_eq!(code, 1, "{args:?}: {stdout}");
    }
}

#[test]
fn a_tracked_symlink_checked_out_as_a_plain_file_is_refused() {
    let dir = fixture("core-symlinks");
    std::fs::write(dir.join("notes/y.md"), PROPOSED).unwrap();
    std::os::unix::fs::symlink("../../notes/y.md", dir.join("docs/adr/ADR-2-b.md")).unwrap();
    commit_all(&dir, "link");
    // What a checkout with `core.symlinks` false holds: a plain file whose
    // content is the link's text, while git still records mode 120000.
    git(&dir, &["config", "core.symlinks", "false"]);
    std::fs::remove_file(dir.join("docs/adr/ADR-2-b.md")).unwrap();
    git(&dir, &["checkout", "--", "docs/adr/ADR-2-b.md"]);
    let meta = std::fs::symlink_metadata(dir.join("docs/adr/ADR-2-b.md")).unwrap();
    assert!(meta.file_type().is_file());
    let (code, report, stdout) = run(&dir, &["check"]);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr/ADR-2-b.md", "{stdout}");
    assert!(
        found[0]["message"].as_str().unwrap().contains("120000"),
        "{stdout}"
    );
    assert_eq!(code, 1, "{stdout}");
    let (code, _, stdout) = run(&dir, &["fix"]);
    assert_eq!(code, 2, "{stdout}");
    assert!(stdout.contains("docs/adr/ADR-2-b.md"), "{stdout}");
}

fn check_stdin(dir: &Path, path: &str, content: &str) -> (i32, serde_json::Value, String) {
    use std::io::Write;
    let mut child = common::urzua()
        .args(["check", "--stdin-path", path])
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(content.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let json = serde_json::from_str(&stdout).unwrap_or(serde_json::Value::Null);
    (out.status.code().unwrap_or(-1), json, stdout)
}

#[test]
fn check_stdin_path_on_a_symlinked_record_runs_the_rule_and_reports_it() {
    let dir = fixture("stdin");
    std::fs::write(dir.join("notes/y.md"), PROPOSED).unwrap();
    std::os::unix::fs::symlink("../../notes/y.md", dir.join("docs/adr/ADR-2-b.md")).unwrap();
    commit_all(&dir, "link");
    let (code, report, stdout) = check_stdin(&dir, "docs/adr/ADR-2-b.md", PROPOSED);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr/ADR-2-b.md", "{stdout}");
    assert_eq!(code, 1, "{stdout}");
    let ran = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["rule"] == RULE)
        .cloned()
        .unwrap();
    assert_eq!(ran["status"], "ran", "{stdout}");
    // An honest record judged the same way has nothing to report.
    let (_, report, stdout) = check_stdin(&dir, PATH_1, PROPOSED);
    assert!(escapes(&report).is_empty(), "{stdout}");
    assert_ne!(report["blocking"], true, "{stdout}");
}

#[test]
fn check_stdin_path_under_a_symlinked_type_directory_reports_it() {
    let dir = fixture("stdin-dir");
    link_directory(&dir, "docs/adr", "notes/adr", "../notes/adr");
    let (code, report, stdout) = check_stdin(&dir, "docs/adr/ADR-7-new.md", PROPOSED);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr", "{stdout}");
    assert_eq!(code, 1, "{stdout}");
}

const WAIVER_TYPE: &str = "  waiver:\n    dir: \"docs/waiver\"\n    role: suppression\n    required_fields: [Rule, Scope, Reason]\n    known_fields: [Expires]\n    header_shape: yaml-frontmatter\nauthority:\n";

#[test]
fn a_waiver_does_not_suppress_the_finding() {
    let dir = fixture("waived");
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        CONFIG.replacen("authority:\n", WAIVER_TYPE, 1),
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("docs/waiver")).unwrap();
    std::fs::write(dir.join("notes/y.md"), PROPOSED).unwrap();
    std::os::unix::fs::symlink("../../notes/y.md", dir.join("docs/adr/ADR-2-b.md")).unwrap();
    std::fs::write(
        dir.join("docs/waiver/WAIVER-1-w.md"),
        format!("---\nRule: {RULE}\nScope: docs/adr/ADR-2-b.md\nReason: held\nExpires: 2999-01-01\n---\n# w\n"),
    )
    .unwrap();
    commit_all(&dir, "link and waive");
    let (code, report, stdout) = run(&dir, &["check"]);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert!(found[0]["waived"].is_null(), "{stdout}");
    assert_eq!(report["blocking"], true, "{stdout}");
    assert_eq!(code, 1, "{stdout}");
}

#[test]
fn a_symlinked_folder_beneath_a_recursive_type_directory_is_a_blocking_finding_naming_it() {
    let dir = fixture("recursive-sub");
    let recursive = CONFIG.replace(
        "dir: \"docs/adr\"\n",
        "dir: \"docs/adr\"\n    recursive: true\n",
    );
    std::fs::write(dir.join(".urzua/config.yaml"), recursive).unwrap();
    std::fs::create_dir_all(dir.join("docs/adr/sub")).unwrap();
    std::fs::write(dir.join("docs/adr/sub/ADR-5-e.md"), PROPOSED).unwrap();
    commit_all(&dir, "nested record");
    git(&dir, &["tag", "nested"]);
    link_directory(&dir, "docs/adr/sub", "notes/sub", "../../notes/sub");
    std::fs::write(dir.join("notes/sub/ADR-5-e.md"), ACCEPTED).unwrap();
    commit_all(&dir, "flip behind the link");
    let mallory = actors(&dir, "mallory");
    for args in [
        &["check"][..],
        &["check", "--base", "nested", "--actors", &mallory][..],
    ] {
        let (code, report, stdout) = run(&dir, args);
        let found = escapes(&report);
        assert_eq!(found.len(), 1, "{args:?}: {stdout}");
        assert_eq!(found[0]["file"], "docs/adr/sub", "{args:?}: {stdout}");
        assert!(
            found[0]["message"].as_str().unwrap().contains("notes/sub"),
            "{args:?}: {stdout}"
        );
        assert_eq!(report["blocking"], true, "{args:?}: {stdout}");
        assert_eq!(code, 1, "{args:?}: {stdout}");
    }
}

#[test]
fn a_symlinked_record_folder_of_a_folder_layout_type_is_a_blocking_finding_naming_it() {
    let dir = fixture("folder-layout");
    let folder = CONFIG.replace(
        "dir: \"docs/adr\"\n",
        "dir: \"docs/adr\"\n    layout: folder\n    entry: README.md\n",
    );
    std::fs::write(dir.join(".urzua/config.yaml"), folder).unwrap();
    git(&dir, &["rm", "-q", PATH_1]);
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join("notes/ADR-6-f")).unwrap();
    std::fs::write(dir.join("notes/ADR-6-f/README.md"), PROPOSED).unwrap();
    std::os::unix::fs::symlink("../../notes/ADR-6-f", dir.join("docs/adr/ADR-6-f")).unwrap();
    commit_all(&dir, "linked record folder");
    let (code, report, stdout) = run(&dir, &["check"]);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr/ADR-6-f", "{stdout}");
    assert_eq!(code, 1, "{stdout}");
}

#[test]
fn check_stdin_path_on_an_untracked_link_at_a_governed_path_reports_it() {
    let dir = fixture("stdin-untracked");
    std::fs::write(dir.join("notes/y.md"), PROPOSED).unwrap();
    commit_all(&dir, "target");
    // Not added: git does not track the link, so only the proposal names it.
    std::os::unix::fs::symlink("../../notes/y.md", dir.join("docs/adr/ADR-2-b.md")).unwrap();
    let (code, report, stdout) = check_stdin(&dir, "docs/adr/ADR-2-b.md", PROPOSED);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr/ADR-2-b.md", "{stdout}");
    assert_eq!(code, 1, "{stdout}");
}

/// Commits `linked` as a link to `link_text`, then checks it out as a checkout
/// with `core.symlinks` false would: a plain file holding the link's text,
/// which git's index alone records as a link.
fn link_directory_without_symlinks(dir: &Path, linked: &str, target: &str, link_text: &str) {
    link_directory(dir, linked, target, link_text);
    git(dir, &["config", "core.symlinks", "false"]);
    std::fs::remove_file(dir.join(linked)).unwrap();
    git(dir, &["checkout", "--", linked]);
    let meta = std::fs::symlink_metadata(dir.join(linked)).unwrap();
    assert!(meta.file_type().is_file());
}

#[test]
fn a_type_directory_git_records_as_a_symlink_but_checked_out_as_a_plain_file_is_refused() {
    for (name, linked, target, link_text, shown) in [
        (
            "type-dir-plain",
            "docs/adr",
            "notes/adr2",
            "../notes/adr2",
            "notes/adr2",
        ),
        (
            "parent-dir-plain",
            "docs",
            "elsewhere",
            "elsewhere",
            "elsewhere",
        ),
    ] {
        let dir = fixture(name);
        link_directory_without_symlinks(&dir, linked, target, link_text);
        for args in [
            &["check"][..],
            &["check", "docs/"][..],
            &["check", "--base", "base"][..],
        ] {
            let (code, report, stdout) = run(&dir, args);
            if linked == "docs" && args.len() == 2 {
                // `docs/` names a directory where this checkout holds a plain
                // file: the run cannot start, and says so, rather than pass.
                assert_eq!(code, 2, "{name} {args:?}: {stdout}");
                assert_eq!(report["status"], "not-run", "{name} {args:?}: {stdout}");
                assert!(stdout.contains("docs/"), "{name} {args:?}: {stdout}");
                continue;
            }
            let found = escapes(&report);
            assert_eq!(found.len(), 1, "{name} {args:?}: {stdout}");
            assert_eq!(found[0]["file"], linked, "{name} {args:?}: {stdout}");
            let message = found[0]["message"].as_str().unwrap();
            assert!(message.contains(shown), "{name} {args:?}: {stdout}");
            assert!(message.contains("120000"), "{name} {args:?}: {stdout}");
            assert_eq!(report["blocking"], true, "{name} {args:?}: {stdout}");
            assert_eq!(code, 1, "{name} {args:?}: {stdout}");
        }
        for args in [&["graph"][..], &["fix"][..]] {
            let (code, _, stdout) = run(&dir, args);
            assert_eq!(code, 2, "{name} {args:?}: {stdout}");
            assert!(stdout.contains(linked), "{name} {args:?}: {stdout}");
        }
    }
}

#[test]
fn a_folder_link_beneath_a_recursive_type_held_as_a_plain_file_names_its_target() {
    let dir = fixture("recursive-plain");
    let recursive = CONFIG.replace(
        "dir: \"docs/adr\"\n",
        "dir: \"docs/adr\"\n    recursive: true\n",
    );
    std::fs::write(dir.join(".urzua/config.yaml"), recursive).unwrap();
    std::fs::create_dir_all(dir.join("docs/adr/sub")).unwrap();
    std::fs::write(dir.join("docs/adr/sub/ADR-5-e.md"), PROPOSED).unwrap();
    commit_all(&dir, "nested record");
    link_directory_without_symlinks(&dir, "docs/adr/sub", "notes/sub", "../../notes/sub");
    let (code, report, stdout) = run(&dir, &["check"]);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr/sub", "{stdout}");
    let message = found[0]["message"].as_str().unwrap();
    assert!(message.contains("notes/sub"), "{stdout}");
    assert!(!message.contains("to docs/adr/sub"), "{stdout}");
    assert_eq!(code, 1, "{stdout}");
}

#[test]
fn a_file_link_beneath_a_recursive_type_is_refused_with_a_message_about_a_file() {
    let dir = fixture("recursive-file-link");
    let recursive = CONFIG.replace(
        "dir: \"docs/adr\"\n",
        "dir: \"docs/adr\"\n    recursive: true\n",
    );
    std::fs::write(dir.join(".urzua/config.yaml"), recursive).unwrap();
    std::fs::create_dir_all(dir.join("docs/adr/sub")).unwrap();
    std::fs::write(dir.join("notes/data.txt"), "data\n").unwrap();
    std::os::unix::fs::symlink("../../../notes/data.txt", dir.join("docs/adr/sub/data.txt"))
        .unwrap();
    commit_all(&dir, "file link");
    let (code, report, stdout) = run(&dir, &["check"]);
    let found = escapes(&report);
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["file"], "docs/adr/sub/data.txt", "{stdout}");
    let message = found[0]["message"].as_str().unwrap();
    assert!(message.contains("notes/data.txt"), "{stdout}");
    assert!(message.contains("a file"), "{stdout}");
    assert!(!message.contains("every record behind it"), "{stdout}");
    assert_eq!(code, 1, "{stdout}");
}
