//! MILE-427, ADR-78 (amendment of 2026-12-14): the post-command report is
//! correct and short by default. A shell inside a submodule git cannot open is
//! judged through the governed repository; a command that genuinely cannot be
//! judged says so once per session per cause, in one line; a gated move is
//! reported at every level. Real git fixtures and the real binary.

mod common;

use std::path::Path;
use std::process::{Command, Output, Stdio};

const PATH_1: &str = "docs/adr/ADR-1-a.md";
const GOOD: &str =
    "---\nEmbodiment: Implemented\nRealized-by: code:src/a.rs\n---\n# ADR-1: T\n\nprose\n";
const BAD: &str =
    "---\nEmbodiment: Not started\nRealized-by: code:src/a.rs\n---\n# ADR-1: T\n\nprose\n";

fn config(post: &str) -> String {
    format!("schema_version: 2\nembodiment:\n  drift: Drift detected\n  tiers:\n    - {{state: Verified, evidence: test, claims_built: true}}\n    - {{state: Implemented, evidence: code, claims_built: true}}\n    - {{state: Specified, evidence: spec}}\n  none: Not started\nrules: {{embodiment.consistency: error}}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: []\n    known_fields: [\"Embodiment\", \"Realized-by\", \"Status\"]\n    companion_fields:\n      - [embodiment_state, embodiment_locator]\n    statuses:\n      values: [Proposed, Accepted]\nharness:\n  adapters: [claude-code]\n  guardrails:\n    acceptance: {{enabled: true}}\n    session-start: {{enabled: true}}\n    post-command: {post}\nauthority:\n  deciders:\n    maintainers: {{logins: [Alice]}}\n  gates:\n    - {{type: adr, to: [Accepted], by: maintainers}}\n")
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn fixture(name: &str, config: &str, record: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-postout-{name}"));
    for d in ["docs/adr", "src", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join(".gitignore"), ".urzua/cache/\n").unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(dir.join(PATH_1), record).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

/// A submodule whose gitfile points at a modules directory that does not
/// exist, as in a worktree where submodules were never initialised.
fn break_a_submodule(dir: &Path) -> std::path::PathBuf {
    let lib = dir.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    git(&lib, &["init", "-q"]);
    git(&lib, &["config", "user.email", "t@example.com"]);
    git(&lib, &["config", "user.name", "t"]);
    git(&lib, &["commit", "-q", "--allow-empty", "-m", "lib"]);
    git(dir, &["add", "lib"]);
    git(dir, &["commit", "-q", "-m", "submodule"]);
    std::fs::remove_dir_all(lib.join(".git")).unwrap();
    std::fs::write(lib.join(".git"), "gitdir: ../.git/modules/lib\n").unwrap();
    lib
}

fn run(dir: &Path, args: &[&str], stdin: &str, project: Option<&Path>) -> Output {
    let mut c = common::urzua();
    c.args(args)
        .current_dir(dir)
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(p) = project {
        c.env("CLAUDE_PROJECT_DIR", p);
    }
    let mut child = c.spawn().unwrap();
    common::write_stdin(&mut child, stdin);
    child.wait_with_output().unwrap()
}

fn post(cwd: &Path) -> serde_json::Value {
    let req = serde_json::json!({
        "event": "post-command", "tool": "Bash", "paths": [], "actor": "agent",
        "cwd": cwd.to_string_lossy(),
    })
    .to_string();
    let out = run(cwd, &["harness", "run", "post-command"], &req, None);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"))
}

fn session_start(dir: &Path) {
    let req = serde_json::json!({"event": "session-start", "cwd": dir.to_string_lossy()});
    let out = run(
        dir,
        &["harness", "run", "session-start"],
        &req.to_string(),
        None,
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

fn text<'a>(v: &'a serde_json::Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

#[test]
fn a_shell_inside_a_broken_submodule_is_judged_through_the_governed_repository() {
    let dir = fixture("submodule", &config("{enabled: true}"), GOOD);
    let lib = break_a_submodule(&dir);
    std::fs::write(dir.join(PATH_1), BAD).unwrap();
    let v = post(&lib);
    assert_eq!(v["verdict"], "allow-with-warnings", "{v}");
    assert_eq!(v["checked"], serde_json::json!([PATH_1]), "{v}");
    assert!(text(&v, "agent").contains("embodiment.consistency"), "{v}");
}

#[test]
fn a_broken_submodule_shell_with_no_output_setting_prints_nothing_for_a_clean_tree() {
    let dir = fixture("submodule-quiet", &config("{enabled: true}"), GOOD);
    let lib = break_a_submodule(&dir);
    let payload = serde_json::json!({
        "hook_event_name": "PostToolUse", "tool_name": "Bash", "cwd": lib.to_string_lossy(),
        "tool_input": {"command": "true"}, "tool_response": {"stdout": ""},
    })
    .to_string();
    for project in [None, Some(dir.as_ref())] {
        let out = run(
            &lib,
            &["harness", "hook", "claude-code", "post-command"],
            &payload,
            project,
        );
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert!(
            out.stdout.is_empty(),
            "a clean tree says nothing: {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
}

/// An index git cannot read makes `git status` fail in the governed
/// repository itself: a cause that genuinely cannot be judged.
fn corrupt_index(dir: &Path) {
    std::fs::write(dir.join(".git/index"), "not an index").unwrap();
}

#[test]
fn an_unjudged_cause_is_one_short_line_once_per_session_then_silent() {
    let dir = fixture("once", &config("{enabled: true}"), GOOD);
    corrupt_index(&dir);
    let first = post(&dir);
    assert_eq!(first["verdict"], "allow-unjudged", "{first}");
    let person = text(&first, "person");
    assert!(person.contains("NOT judged"), "{first}");
    assert!(
        !person.contains('\n') && !person.contains("no success is claimed"),
        "short by default: {first}"
    );
    assert!(!text(&first, "agent").is_empty(), "{first}");

    let again = post(&dir);
    assert_eq!(
        again["verdict"], "allow-unjudged",
        "still stated in JSON: {again}"
    );
    assert_eq!(text(&again, "person"), "", "{again}");
    assert_eq!(text(&again, "agent"), "", "{again}");

    session_start(&dir);
    let next = post(&dir);
    assert!(
        text(&next, "person").contains("NOT judged"),
        "a new session is told again: {next}"
    );
}

/// A host that sends its session id starts the memory afresh on a new id,
/// whether or not the session-start guardrail ran.
#[test]
fn a_new_host_session_id_is_told_again() {
    let dir = fixture("session-id", &config("{enabled: true}"), GOOD);
    corrupt_index(&dir);
    let said = |session: &str| {
        let req = serde_json::json!({
            "event": "post-command", "tool": "Bash", "paths": [], "actor": "agent",
            "cwd": dir.to_string_lossy(), "session": session,
        });
        let out = run(
            &dir,
            &["harness", "run", "post-command"],
            &req.to_string(),
            None,
        );
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        text(&v, "person").to_string()
    };
    assert!(said("one").contains("NOT judged"));
    assert_eq!(said("one"), "");
    assert!(
        said("two").contains("NOT judged"),
        "a new session id is told again"
    );
}

#[test]
fn the_verbose_level_and_repeat_setting_restore_the_full_repeated_report() {
    let dir = fixture(
        "verbose",
        &config("{enabled: true, output: {level: verbose, repeat: true}}"),
        GOOD,
    );
    corrupt_index(&dir);
    for _ in 0..2 {
        let v = post(&dir);
        assert!(text(&v, "person").contains("no success is claimed"), "{v}");
    }
}

#[test]
fn a_gated_move_is_reported_at_the_silent_level() {
    let proposed = "---\nStatus: Proposed\n---\n# ADR-1: T\n\nprose\n";
    let dir = fixture(
        "silent-gated",
        &config("{enabled: true, output: {level: silent}}"),
        proposed,
    );
    std::fs::write(
        dir.join(PATH_1),
        proposed.replace("Status: Proposed", "Status: Accepted"),
    )
    .unwrap();
    let v = post(&dir);
    assert_eq!(v["gated_moves"].as_array().map_or(0, Vec::len), 1, "{v}");
    assert!(text(&v, "person").contains(PATH_1), "{v}");
    assert!(!text(&v, "agent").is_empty(), "{v}");
}

/// The walk's file cap has a floor of 50 000 that configuration cannot lower,
/// so the fixture holds one file more, gitignored to keep `git status` small.
#[test]
fn the_file_cap_note_is_said_once_per_session() {
    let cfg = config("{enabled: true}")
        .replace(
            "  guardrails:\n",
            "  guardrails:\n    protected-paths: {enabled: true}\n",
        )
        .replace(
            "  gates:\n",
            "  gates:\n    - {paths: [ops], by: maintainers}\n",
        );
    let dir = fixture("cap", &cfg, GOOD);
    std::fs::write(dir.join(".gitignore"), ".urzua/cache/\nops/\n").unwrap();
    git(&dir, &["commit", "-q", "-am", "ignore ops"]);
    let ops = dir.join("ops");
    std::fs::create_dir_all(&ops).unwrap();
    for i in 0..=50_000 {
        std::fs::write(ops.join(i.to_string()), "").unwrap();
    }
    let first = post(&dir);
    assert!(text(&first, "agent").contains("file cap"), "{first}");
    let again = post(&dir);
    assert!(!text(&again, "agent").contains("file cap"), "{again}");
    assert_eq!(text(&again, "person"), "", "{again}");
}

/// A gated path an unjudged command changed is told on every command, the
/// once-per-session memory notwithstanding.
#[test]
fn an_unjudged_command_still_names_its_gated_paths_every_time() {
    let cfg = config("{enabled: true}")
        .replace(
            "  guardrails:\n",
            "  guardrails:\n    protected-paths: {enabled: true}\n",
        )
        .replace(
            "  gates:\n",
            "  gates:\n    - {paths: [ops], by: maintainers}\n",
        );
    let dir = fixture("unjudged-gated", &cfg, GOOD);
    std::fs::create_dir_all(dir.join("ops")).unwrap();
    std::fs::write(dir.join("ops/run.sh"), "one\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "ops"]);
    session_start(&dir);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        cfg.replace(
            "post-command: {enabled: true}",
            "post-command: {enabled: true, base_match: loud}",
        ),
    )
    .unwrap();
    std::fs::write(dir.join("ops/run.sh"), "two\n").unwrap();
    for _ in 0..2 {
        let v = post(&dir);
        assert_eq!(v["verdict"], "allow-unjudged", "{v}");
        assert!(text(&v, "person").contains("ops/run.sh"), "{v}");
    }
}

fn protected_ops_config(post: &str) -> String {
    config(post)
        .replace(
            "  guardrails:\n",
            "  guardrails:\n    protected-paths: {enabled: true}\n",
        )
        .replace(
            "  gates:\n",
            "  gates:\n    - {paths: [ops], by: maintainers}\n",
        )
}

/// The cap first crossed after an earlier judged command still says so: the
/// note is remembered only once it has been said.
#[test]
fn the_file_cap_note_is_said_when_the_cap_is_first_crossed_later_in_the_session() {
    let dir = fixture("cap-later", &protected_ops_config("{enabled: true}"), GOOD);
    std::fs::write(dir.join(".gitignore"), ".urzua/cache/\nops/\n").unwrap();
    git(&dir, &["commit", "-q", "-am", "ignore ops"]);
    session_start(&dir);
    std::fs::write(dir.join("src/a.rs"), "fn a() { }\n").unwrap();
    let judged = post(&dir);
    assert!(!text(&judged, "agent").contains("file cap"), "{judged}");
    let ops = dir.join("ops");
    std::fs::create_dir_all(&ops).unwrap();
    for i in 0..=50_001 {
        std::fs::write(ops.join(i.to_string()), "").unwrap();
    }
    let crossed = post(&dir);
    assert!(text(&crossed, "agent").contains("file cap"), "{crossed}");
}

/// A submodule's pointer is still a change: moving it, uncommitted, at a gated
/// and protected path is reported.
#[test]
fn a_moved_submodule_pointer_at_a_protected_path_is_reported() {
    let cfg = protected_ops_config("{enabled: true}").replace("[ops]", "[vendor]");
    let dir = fixture("vendor", &cfg, GOOD);
    let vendor = dir.join("vendor");
    std::fs::create_dir_all(&vendor).unwrap();
    git(&vendor, &["init", "-q"]);
    git(&vendor, &["config", "user.email", "t@example.com"]);
    git(&vendor, &["config", "user.name", "t"]);
    git(&vendor, &["commit", "-q", "--allow-empty", "-m", "one"]);
    git(&dir, &["add", "vendor"]);
    git(&dir, &["commit", "-q", "-m", "vendor"]);
    session_start(&dir);
    git(&vendor, &["commit", "-q", "--allow-empty", "-m", "two"]);
    let v = post(&dir);
    let changes = v["protected_changes"].as_array().map_or(0, Vec::len);
    assert!(changes >= 1, "{v}");
    assert!(text(&v, "person").contains("vendor"), "{v}");
}

fn adapter(dir: &Path, session: &str) -> String {
    let payload = serde_json::json!({
        "hook_event_name": "PostToolUse", "tool_name": "Bash", "cwd": dir.to_string_lossy(),
        "session_id": session, "tool_input": {"command": "true"}, "tool_response": {"stdout": ""},
    })
    .to_string();
    let out = run(
        dir,
        &["harness", "hook", "claude-code", "post-command"],
        &payload,
        Some(dir),
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn the_claude_code_adapter_hands_on_the_session_id() {
    let dir = fixture("adapter-session", &config("{enabled: true}"), GOOD);
    corrupt_index(&dir);
    assert!(adapter(&dir, "a").contains("NOT judged"));
    assert_eq!(adapter(&dir, "a"), "", "the same session is not told twice");
    assert!(
        adapter(&dir, "b").contains("NOT judged"),
        "a new session id is told again"
    );
}

#[test]
fn with_findings_off_the_agent_is_not_told_them_and_the_json_keeps_them() {
    let dir = fixture(
        "findings-off",
        &config("{enabled: true, output: {findings: false}}"),
        GOOD,
    );
    std::fs::write(dir.join(PATH_1), BAD).unwrap();
    let v = post(&dir);
    assert_eq!(v["findings"].as_array().map_or(0, Vec::len), 1, "{v}");
    assert!(!text(&v, "agent").contains("embodiment.consistency"), "{v}");
}

#[test]
fn with_detail_on_the_agent_gets_the_full_findings_report() {
    let dir = fixture(
        "detail-on",
        &config("{enabled: true, output: {detail: true}}"),
        GOOD,
    );
    std::fs::write(dir.join(PATH_1), BAD).unwrap();
    let v = post(&dir);
    assert!(text(&v, "agent").contains("remain the hard gate"), "{v}");
    let plain = fixture("detail-off", &config("{enabled: true}"), GOOD);
    std::fs::write(plain.join(PATH_1), BAD).unwrap();
    let v = post(&plain);
    assert!(!text(&v, "agent").contains("remain the hard gate"), "{v}");
}

/// With no commit yet git names no top level, and the governed root stands
/// in: an unjudged command still names the gated paths it changed, read from
/// that root's baseline.
#[test]
fn a_repository_with_no_commit_yet_still_names_the_gated_paths_of_an_unjudged_command() {
    let dir = common::TempDir::new("urzua-postout-unborn");
    for d in ["docs/adr", "src", ".urzua", "ops"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    let cfg = protected_ops_config("{enabled: true}");
    std::fs::write(dir.join(".gitignore"), ".urzua/cache/\n").unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), &cfg).unwrap();
    std::fs::write(dir.join(PATH_1), GOOD).unwrap();
    std::fs::write(dir.join("ops/run.sh"), "one\n").unwrap();
    session_start(&dir);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        cfg.replace(
            "post-command: {enabled: true}",
            "post-command: {enabled: true, base_match: loud}",
        ),
    )
    .unwrap();
    std::fs::write(dir.join("ops/run.sh"), "two\n").unwrap();
    let v = post(&dir);
    assert_eq!(v["verdict"], "allow-unjudged", "{v}");
    assert!(text(&v, "person").contains("ops/run.sh"), "{v}");
}

#[test]
fn a_request_that_cannot_be_used_is_one_short_line() {
    let dir = fixture("bad-request", &config("{enabled: true}"), GOOD);
    let gone = serde_json::json!({"event": "post-command", "cwd": "/nonexistent/urzua-gone"});
    let said = |stdin: &str| {
        let out = run(&dir, &["harness", "run", "post-command"], stdin, None);
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        text(&v, "person").to_string()
    };
    for stdin in ["not json".to_string(), gone.to_string()] {
        let person = said(&stdin);
        assert!(
            person.contains("NOT judged") && !person.contains("no success is claimed"),
            "{person}"
        );
    }
    assert_eq!(said(&gone.to_string()), "", "the same cause is said once");
}
