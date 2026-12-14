//! The editor hook's output budget (`editor-hook.output`, `SPEC-3`, `SPEC-24`):
//! what a judged edit prints at each level, and each part's own setting, through
//! the engine core every adapter relays (`urzua harness run edit`) and through
//! the Claude Code hook (`urzua harness hook claude-code edit`).

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const SKIPPED: &str = "type.dir-matches-nothing";
const GOOD: &str =
    "---\nStatus: Proposed\nDate: 2026-01-01\n---\n# ADR-1: T\n\n## Context\n\nwhy\n";

fn config(output: &str) -> String {
    format!(
        "schema_version: 2\nrules: {{header.required-fields: error, section.required: warn, type.dir-matches-nothing: warn}}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\", \"Date\"]\n    known_fields: []\n    sections:\n      from: headings\n      required:\n        - {{name: Context}}\nharness:\n  adapters: [claude-code]\n  guardrails:\n    editor-hook:\n      enabled: true\n{output}"
    )
}

fn git(dir: &Path, args: &[&str]) {
    assert!(Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap()
        .success());
}

fn fixture(name: &str, output: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-budget-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join(".urzua/config.yaml"), config(output)).unwrap();
    std::fs::write(dir.join("docs/adr/ADR-1-a.md"), GOOD).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn piped(mut c: Command, root: &Path, stdin: &str) -> std::process::Output {
    let mut child = c
        .current_dir(root)
        .env_remove("URZUA_HOOK_OVERRIDE")
        .env_remove("URZUA_HOOK_REASON")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// The engine's verdict, as any adapter receives it.
fn engine(root: &Path, content: &str) -> serde_json::Value {
    let request = serde_json::json!({
        "event": "edit", "tool": "Write", "actor": "agent",
        "cwd": root.to_string_lossy(), "paths": ["docs/adr/ADR-1-a.md"], "content": content,
    });
    let mut c = common::urzua();
    c.args(["harness", "run", "edit"]);
    let out = piped(c, root, &request.to_string());
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"))
}

/// Everything the Claude Code hook prints for a Write of the record.
fn claude_code(root: &Path, content: &str) -> String {
    let file = root.join("docs/adr/ADR-1-a.md");
    claude_code_tool(
        root,
        "Write",
        serde_json::json!({"file_path": file.to_string_lossy(), "content": content}),
    )
}

/// The same, for the MCP route of the Claude Code hook: a file-writing MCP tool.
fn claude_code_mcp(root: &Path, content: &str) -> String {
    let file = root.join("docs/adr/ADR-1-a.md");
    claude_code_tool(
        root,
        "mcp__fs__write_file",
        serde_json::json!({"path": file.to_string_lossy(), "content": content}),
    )
}

fn claude_code_tool(root: &Path, tool: &str, input: serde_json::Value) -> String {
    let payload = serde_json::json!({
        "hook_event_name": "PreToolUse", "session_id": "s", "permission_mode": "default",
        "cwd": root.to_string_lossy(), "tool_name": tool, "tool_input": input,
    });
    let mut c = common::urzua();
    c.args(["harness", "hook", "claude-code", "edit"]);
    let out = piped(c, root, &payload.to_string());
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn warned() -> String {
    GOOD.replace("## Context\n\nwhy\n", "prose\n")
}

fn blocked() -> String {
    GOOD.replace("Date: 2026-01-01\n", "")
}

fn message(v: &serde_json::Value) -> &str {
    v["message"].as_str().unwrap()
}

#[test]
fn a_passing_edit_at_the_default_level_prints_one_short_line() {
    let root = fixture("short-pass", "");
    let v = engine(&root, GOOD);
    assert_eq!(v["verdict"], "allow", "{v}");
    let m = message(&v);
    assert!(m.len() <= 80 && !m.contains('\n'), "{m}");
    assert!(m.contains("ADR-1-a.md") && m.contains("rules"), "{m}");
    assert!(!m.contains(SKIPPED), "{m}");

    let out = claude_code(&root, GOOD);
    assert!(out.len() <= 200, "{} bytes: {out}", out.len());
    assert!(!out.contains("systemMessage"), "{out}");
    assert!(!out.contains(SKIPPED), "{out}");
}

#[test]
fn a_warning_at_the_default_level_is_one_line_sent_to_the_agent_once() {
    let root = fixture("short-warn", "");
    let v = engine(&root, &warned());
    assert_eq!(v["verdict"], "allow-with-warnings", "{v}");
    let m = message(&v);
    assert_eq!(m.matches("[section.required]").count(), 1, "{m}");
    assert!(m.lines().count() <= 2 && m.len() <= 200, "{m}");
    assert!(!m.contains(SKIPPED), "{m}");

    let out = claude_code(&root, &warned());
    assert!(out.len() <= 320, "{} bytes: {out}", out.len());
    assert!(!out.contains("systemMessage"), "{out}");
    assert_eq!(out.matches("[section.required]").count(), 1, "{out}");
}

#[test]
fn a_block_at_the_default_level_names_the_finding_and_stays_short() {
    let root = fixture("short-block", "");
    let v = engine(&root, &blocked());
    assert_eq!(v["verdict"], "block", "{v}");
    let m = message(&v);
    assert!(m.contains("[header.required-fields]"), "{m}");
    assert!(m.len() <= 300 && !m.contains(SKIPPED), "{m}");

    let out = claude_code(&root, &blocked());
    assert!(out.contains("\"deny\""), "{out}");
    assert!(out.len() <= 450, "{} bytes: {out}", out.len());
}

#[test]
fn the_silent_level_prints_nothing_for_a_pass_or_a_warning_and_still_names_a_block() {
    let root = fixture("silent", "      output: {level: silent}\n");
    for content in [GOOD.to_string(), warned()] {
        assert_eq!(message(&engine(&root, &content)), "");
        assert_eq!(claude_code(&root, &content), "");
    }
    let v = engine(&root, &blocked());
    assert_eq!(v["verdict"], "block", "{v}");
    assert!(message(&v).contains("[header.required-fields]"), "{v}");
}

#[test]
fn the_verbose_level_names_the_skipped_rules_and_tells_the_person() {
    let root = fixture("verbose", "      output: {level: verbose}\n");
    let m = message(&engine(&root, GOOD)).to_string();
    assert!(m.contains(SKIPPED) && m.contains("NOT run here"), "{m}");
    let out = claude_code(&root, &warned());
    assert!(out.contains("systemMessage"), "{out}");
    assert!(out.contains(SKIPPED), "{out}");
    assert!(out.len() <= 1200, "{} bytes: {out}", out.len());
}

#[test]
fn a_part_setting_overrides_the_level() {
    let root = fixture(
        "parts",
        "      output: {level: short, skipped_rules: true, pass_line: false}\n",
    );
    let m = message(&engine(&root, &warned())).to_string();
    assert!(m.contains(SKIPPED), "{m}");
    assert!(!m.contains(" ok"), "{m}");

    let root = fixture(
        "parts-verbose",
        "      output: {level: verbose, system_message: false, warnings: false}\n",
    );
    let out = claude_code(&root, &warned());
    assert!(!out.contains("systemMessage"), "{out}");
    assert!(!out.contains("[section.required]"), "{out}");
}

#[test]
fn an_unknown_output_value_is_a_configuration_error() {
    let root = fixture("bad", "      output: {level: loud}\n");
    let v = engine(&root, GOOD);
    assert_eq!(v["verdict"], "allow-unjudged", "{v}");
    assert!(message(&v).contains("output.level"), "{v}");
}

#[test]
fn the_mcp_route_keeps_the_same_budget_at_each_level() {
    let root = fixture("mcp-short", "");
    let out = claude_code_mcp(&root, &warned());
    assert!(out.len() <= 320, "{} bytes: {out}", out.len());
    assert!(
        !out.contains("systemMessage") && !out.contains(SKIPPED),
        "{out}"
    );
    assert_eq!(out.matches("[section.required]").count(), 1, "{out}");

    let root = fixture("mcp-silent", "      output: {level: silent}\n");
    assert_eq!(claude_code_mcp(&root, &warned()), "");

    let root = fixture("mcp-verbose", "      output: {level: verbose}\n");
    let out = claude_code_mcp(&root, &warned());
    assert!(
        out.contains("systemMessage") && out.contains(SKIPPED),
        "{out}"
    );
}

#[test]
fn the_silent_level_still_reports_an_edit_it_did_not_judge() {
    let root = fixture(
        "silent-unjudged",
        "      output: {level: silent}\nblock_on: nope\n",
    );
    let v = engine(&root, GOOD);
    assert_eq!(v["verdict"], "allow-unjudged", "{v}");
    let out = claude_code(&root, GOOD);
    assert!(out.contains("NOT judge"), "{out}");
}

fn claude_code_at(root: &Path, rel: &str, content: &str) -> serde_json::Value {
    let file = root.join(rel);
    let out = claude_code_tool(
        root,
        "Write",
        serde_json::json!({"file_path": file.to_string_lossy(), "content": content}),
    );
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out:?}"))
}

fn agent_and_person(out: &serde_json::Value) -> (String, String) {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    (
        text(&out["hookSpecificOutput"]["additionalContext"]),
        text(&out["systemMessage"]),
    )
}

const DRIFT_CONFIG: &str = "schema_version: 2\nembodiment:\n  drift: Drift detected\n  tiers:\n    - {state: Verified, evidence: test, claims_built: true}\n    - {state: Implemented, evidence: code, claims_built: true}\n    - {state: Specified, evidence: spec}\n  none: Not started\nrules: {embodiment.consistency: error}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: []\n    known_fields: [\"Embodiment\", \"Realized-by\"]\n    companion_fields:\n      - [embodiment_state, embodiment_locator]\nharness:\n  adapters: [claude-code]\n  guardrails:\n    editor-hook:\n      enabled: true\n";
const DRIFT_RECORD: &str =
    "---\nEmbodiment: Implemented\nRealized-by: code:src/a.rs\n---\n# ADR-1: T\n\nprose\n";

fn shallow_fixture(name: &str, output: &str) -> common::TempDir {
    let src = common::TempDir::new(&format!("urzua-budget-{name}-src"));
    for d in ["docs/adr", "src", ".urzua"] {
        std::fs::create_dir_all(src.join(d)).unwrap();
    }
    git(&src, &["init", "-q"]);
    git(&src, &["config", "user.email", "t@example.com"]);
    git(&src, &["config", "user.name", "t"]);
    std::fs::write(
        src.join(".urzua/config.yaml"),
        format!("{DRIFT_CONFIG}{output}"),
    )
    .unwrap();
    std::fs::write(src.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(src.join("docs/adr/ADR-1-a.md"), DRIFT_RECORD).unwrap();
    git(&src, &["add", "-A"]);
    git(&src, &["commit", "-q", "-m", "one"]);
    std::fs::write(src.join("src/a.rs"), "fn a() { }\n").unwrap();
    git(&src, &["commit", "-q", "-am", "two"]);
    let dst = common::TempDir::new(&format!("urzua-budget-{name}-clone"));
    assert!(Command::new("git")
        .args(["clone", "-q", "--depth", "1"])
        .arg(format!("file://{}", src.display()))
        .arg(&*dst)
        .status()
        .unwrap()
        .success());
    dst
}

fn drift_note_reaches_both(output: &str, name: &str) {
    let root = shallow_fixture(name, output);
    let out = claude_code_at(&root, "docs/adr/ADR-1-a.md", DRIFT_RECORD);
    let (agent, person) = agent_and_person(&out);
    assert!(
        agent.contains("NOT judged here: embodiment drift"),
        "agent: {out}"
    );
    assert!(
        person.contains("NOT judged here: embodiment drift"),
        "person: {out}"
    );
}

#[test]
fn the_drift_note_reaches_the_person_at_the_default_level() {
    drift_note_reaches_both("", "drift-default");
}

#[test]
fn the_drift_note_reaches_the_person_when_every_part_is_off() {
    drift_note_reaches_both("      output: {level: silent}\n", "drift-silent");
}

#[test]
fn the_drift_note_survives_warnings_false() {
    drift_note_reaches_both("      output: {warnings: false}\n", "drift-nowarn");
}

fn pair_fixture(name: &str, output: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-budget-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    let config = format!("schema_version: 2\nrules:\n  header.required-fields: error\n  relation.pair-reciprocity: error\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    known_fields: [\"Supersedes\", \"Superseded-by\"]\nrelation_pairs:\n  - name: supersession\n    forward: \"Supersedes\"\n    inverse: \"Superseded-by\"\n    reciprocity: required\n    types: [adr]\nharness:\n  adapters: [claude-code]\n  guardrails:\n    editor-hook:\n      enabled: true\n{output}");
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    for n in [1, 2] {
        let text = format!("---\nStatus: Proposed\n---\n# ADR-{n}: T\n\nBody.\n");
        std::fs::write(dir.join(format!("docs/adr/ADR-{n}-x.md")), text).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn pending_note_reaches_both(output: &str, name: &str) {
    let root = pair_fixture(name, output);
    let half = "---\nStatus: Proposed\nSupersedes: ADR-2\n---\n# ADR-1: T\n\nBody.\n";
    let out = claude_code_at(&root, "docs/adr/ADR-1-x.md", half);
    let (agent, person) = agent_and_person(&out);
    assert!(agent.contains("urzua fix --apply"), "agent: {out}");
    assert!(person.contains("urzua fix --apply"), "person: {out}");
}

#[test]
fn the_pending_pair_note_reaches_the_person_at_the_default_level() {
    pending_note_reaches_both("", "pair-default");
}

#[test]
fn the_pending_pair_note_reaches_the_person_when_every_part_is_off() {
    pending_note_reaches_both("      output: {level: silent}\n", "pair-silent");
}

#[test]
fn the_pending_pair_note_survives_warnings_false() {
    pending_note_reaches_both("      output: {warnings: false}\n", "pair-nowarn");
}

#[test]
fn an_unknown_output_key_is_a_configuration_error_naming_it() {
    let root = fixture("bad-key", "      output: {loudness: 3}\n");
    let v = engine(&root, GOOD);
    assert_eq!(v["verdict"], "allow-unjudged", "{v}");
    assert!(message(&v).contains("'loudness'"), "{v}");
}

#[test]
fn a_non_boolean_part_value_is_a_configuration_error() {
    let root = fixture("bad-part", "      output: {warnings: maybe}\n");
    let v = engine(&root, GOOD);
    assert_eq!(v["verdict"], "allow-unjudged", "{v}");
    assert!(
        message(&v).contains("warnings must be true or false"),
        "{v}"
    );
}

#[test]
fn a_non_string_output_key_is_reported_as_written() {
    let root = fixture("bad-numkey", "      output: {1: true}\n");
    let v = engine(&root, GOOD);
    assert_eq!(v["verdict"], "allow-unjudged", "{v}");
    assert!(
        !message(&v).contains("'?'") && message(&v).contains("'1'"),
        "{v}"
    );
}

#[test]
fn a_hidden_parent_note_is_counted_in_the_pass_line() {
    let dir = common::TempDir::new("urzua-budget-parent-count");
    for d in ["docs/work", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    let config = "schema_version: 2\nrules:\n  status.children-agreement: error\nrecord_types:\n  work:\n    dir: docs/work\n    prefix: WORK\n    header_shape: yaml-frontmatter\n    required_fields: [Status]\n    known_fields: [Part-of]\n    narrative_fields: []\n    pointer_fields:\n      - {name: Part-of, targets: [work], part_of: true}\n    statuses:\n      values: [Planned, Active, Done, Dropped]\n      initial: [Planned]\n      progress: [Active]\n      success: [Done]\n      failure: [Dropped]\n      transitions:\n        Planned: [Active, Dropped]\n        Active: [Done, Dropped]\n        Done: [Active]\nharness:\n  adapters: [claude-code]\n  guardrails:\n    editor-hook:\n      enabled: true\n      output: {warnings: false}\n";
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    std::fs::write(
        dir.join("docs/work/WORK-1-w.md"),
        "---\nStatus: Planned\n---\n# 1 - Work\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("docs/work/WORK-2-w.md"),
        "---\nStatus: Planned\nPart-of: WORK-1\n---\n# 2 - Work\n",
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    let request = serde_json::json!({
        "event": "edit", "tool": "Write", "actor": "agent", "cwd": dir.to_string_lossy(),
        "paths": ["docs/work/WORK-2-w.md"],
        "content": "---\nStatus: Active\nPart-of: WORK-1\n---\n# 2 - Work\n",
    });
    let mut c = common::urzua();
    c.args(["harness", "run", "edit"]);
    let out = piped(c, &dir, &request.to_string());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(!message(&v).contains("Parent state"), "{v}");
    assert!(message(&v).contains("1 warnings not shown"), "{v}");
}
