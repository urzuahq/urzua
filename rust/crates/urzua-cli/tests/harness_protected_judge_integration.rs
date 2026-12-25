//! The judge of the protected-paths guardrail (`MILE-439`, the maintainer's
//! decision 4282): an edit to a protected path the guardrail would refuse is put
//! to a configured command first, whose verdict allows it with a report line,
//! refuses it, or escalates it to a decider; a command that cannot answer goes
//! to `on_error`. The files urzua keeps itself are never judged, and without a
//! judge nothing changes. Real git repositories and the real binary; the judges
//! are `sh` scripts.
//!
//! Verifies: MILE-439

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const TYPES: &str = "schema_version: 2\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    statuses:\n      values: [Proposed, Accepted, Rejected]\n";
const AUTHORITY: &str = "authority:\n  deciders:\n    maintainers: {logins: [Alice]}\n  gates:\n    - {type: adr, to: [Accepted, Rejected], by: maintainers}\n    - {paths: [\".claude\", \".urzua\"], by: maintainers}\n";
const SETTINGS: &str = ".claude/settings.json";

fn config(judge: &str) -> String {
    format!("{TYPES}harness:\n  adapters: [claude-code]\n  guardrails:\n    acceptance: {{enabled: true}}\n    protected-paths:\n      enabled: true\n{judge}    editor-hook: {{enabled: true}}\n{AUTHORITY}")
}

/// The `judge` key running `sh judge/<script>`, indented under `protected-paths`.
fn judge(script: &str, extra: &str) -> String {
    format!("      judge: {{command: [sh, judge/{script}]{extra}}}\n")
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git should run");
    assert!(out.status.success(), "git {args:?} failed: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

const SCRIPTS: [(&str, &str); 9] = [
    (
        "allow.sh",
        "cat > \"$(git rev-parse --path-format=absolute --git-common-dir)/../judge/payload.json\"\necho '{\"verdict\":\"allow\",\"reason\":\"a harness update\"}'\n",
    ),
    (
        "escalate.sh",
        "cat >/dev/null\necho '{\"verdict\":\"escalate\",\"reason\":\"not a bundle file\"}'\n",
    ),
    (
        "refuse.sh",
        "cat >/dev/null\necho '{\"verdict\":\"refuse\",\"reason\":\"weakens a hook\"}'\n",
    ),
    ("slow.sh", "cat >/dev/null\nsleep 30\n"),
    ("garbage.sh", "cat >/dev/null\necho 'not json at all'\n"),
    (
        "unknown.sh",
        "cat >/dev/null\necho '{\"verdict\":\"maybe\",\"reason\":\"x\"}'\n",
    ),
    (
        "fails.sh",
        "cat >/dev/null\necho '{\"verdict\":\"allow\",\"reason\":\"x\"}'\nexit 3\n",
    ),
    (
        "flood.sh",
        "cat >/dev/null\nhead -c 70000 /dev/zero | tr '\\0' 'x'\n",
    ),
    (
        "silent.sh",
        "cat >/dev/null\necho '{\"verdict\":\"allow\",\"reason\":\"x\"}'\n",
    ),
];

fn fixture(name: &str, config: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-protected-judge-{name}"));
    fill(&dir, config);
    dir
}

/// A committed repository at `dir`, with `config`, the record and the judges.
fn fill(dir: &Path, config: &str) {
    for d in ["docs/adr", ".urzua", ".claude", "judge"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.email", "t@example.com"]);
    git(dir, &["config", "user.name", "t"]);
    std::fs::write(
        dir.join(".gitignore"),
        ".urzua/cache/\njudge/payload.json\n",
    )
    .unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    std::fs::write(dir.join(SETTINGS), "{}\n").unwrap();
    std::fs::write(
        dir.join("docs/adr/ADR-1-a.md"),
        "---\nStatus: Proposed\n---\n# ADR-1: T\n\nprose\n",
    )
    .unwrap();
    for (file, text) in SCRIPTS {
        std::fs::write(dir.join("judge").join(file), text).unwrap();
    }
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "fixture"]);
}

fn run_with_stdin(c: &mut Command, stdin: &str) -> Output {
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// `urzua harness run edit` for an agent's Write of `content` to `path`.
fn run_edit(dir: &Path, path: &str, content: &str) -> (i32, serde_json::Value) {
    let request = serde_json::json!({
        "event": "edit", "tool": "Write", "paths": [path], "content": content,
        "actor": "agent", "cwd": dir.to_string_lossy(),
    });
    let mut c = common::urzua();
    c.args(["harness", "run", "edit"]).current_dir(dir);
    let out = run_with_stdin(&mut c, &request.to_string());
    let v = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"));
    (out.status.code().unwrap(), v)
}

/// The Claude Code hook for a Write of `content` to `path`.
fn hook_write(dir: &Path, path: &str, content: &str) -> serde_json::Value {
    let payload = serde_json::json!({
        "tool_name": "Write", "cwd": dir.to_string_lossy(),
        "tool_input": {"file_path": dir.join(path).to_string_lossy(), "content": content},
    });
    hook(dir, &payload)
}

fn hook(dir: &Path, payload: &serde_json::Value) -> serde_json::Value {
    let out = common::run_hook(dir, "edit", &payload.to_string(), None, Some(dir), &[]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    if out.stdout.is_empty() {
        return serde_json::Value::Null;
    }
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"))
}

fn message(v: &serde_json::Value) -> &str {
    v["message"].as_str().unwrap_or_default()
}

#[test]
fn an_allowing_judge_lets_the_edit_through_with_a_report_line() {
    let dir = fixture("allow", &config(&judge("allow.sh", "")));
    let (code, v) = run_edit(&dir, SETTINGS, "{\"a\": 1}\n");
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["verdict"], "allow", "{v}");
    let line = "protected-paths: .claude/settings.json allowed by the judge: a harness update";
    assert!(
        v["agent"].as_str().unwrap_or_default().contains(line),
        "{v}"
    );
    let h = hook_write(&dir, SETTINGS, "{\"a\": 1}\n");
    assert_eq!(
        h["hookSpecificOutput"]["permissionDecision"],
        serde_json::Value::Null,
        "{h}"
    );
    assert!(
        h["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap_or_default()
            .contains(line),
        "{h}"
    );
}

#[test]
fn an_mcp_write_the_judge_allows_carries_the_report_line() {
    let dir = fixture("mcp-allow", &config(&judge("allow.sh", "")));
    let payload = serde_json::json!({
        "tool_name": "mcp__fs__write_file", "cwd": dir.to_string_lossy(),
        "tool_input": {"path": dir.join(SETTINGS).to_string_lossy(), "content": "{}\n"},
    });
    let h = hook(&dir, &payload);
    assert_eq!(
        h["hookSpecificOutput"]["permissionDecision"],
        serde_json::Value::Null,
        "{h}"
    );
    assert!(
        h["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap_or_default()
            .contains("allowed by the judge: a harness update"),
        "{h}"
    );
    let payload: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("judge/payload.json")).unwrap())
            .unwrap();
    assert_eq!(payload["tool"], "mcp", "{payload}");
}

#[test]
fn an_escalating_judge_refuses_and_names_a_decider() {
    let dir = fixture("escalate", &config(&judge("escalate.sh", "")));
    let (code, v) = run_edit(&dir, SETTINGS, "{}\n");
    assert_eq!((code, v["verdict"].as_str()), (1, Some("block")), "{v}");
    assert!(
        message(&v).contains("not a bundle file; a decider must approve this"),
        "{v}"
    );
    let h = hook_write(&dir, SETTINGS, "{}\n");
    assert_eq!(h["hookSpecificOutput"]["permissionDecision"], "deny", "{h}");
}

#[test]
fn a_refusing_judge_refuses_with_its_reason() {
    let dir = fixture("refuse", &config(&judge("refuse.sh", "")));
    let (code, v) = run_edit(&dir, SETTINGS, "{}\n");
    assert_eq!((code, v["verdict"].as_str()), (1, Some("block")), "{v}");
    assert!(message(&v).contains("weakens a hook"), "{v}");
    assert!(!message(&v).contains("a decider must approve"), "{v}");
}

#[test]
fn a_judge_that_times_out_goes_to_on_error() {
    let dir = fixture("timeout", &config(&judge("slow.sh", ", timeout_s: 1")));
    let started = std::time::Instant::now();
    let (code, v) = run_edit(&dir, SETTINGS, "{}\n");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(20),
        "the judge was not killed"
    );
    assert_eq!(code, 1, "{v}");
    assert!(message(&v).contains("timed out after 1s"), "{v}");
    assert!(message(&v).contains("a decider must approve this"), "{v}");
    let dir = fixture(
        "timeout-refuse",
        &config(&judge("slow.sh", ", timeout_s: 1, on_error: refuse")),
    );
    let (code, v) = run_edit(&dir, SETTINGS, "{}\n");
    assert_eq!(code, 1, "{v}");
    assert!(message(&v).contains("timed out after 1s"), "{v}");
    assert!(!message(&v).contains("a decider must approve"), "{v}");
}

#[test]
fn a_judge_that_answers_garbage_goes_to_on_error() {
    for (script, why) in [
        ("garbage.sh", "not a verdict"),
        ("unknown.sh", "'maybe'"),
        ("fails.sh", "exit status 3"),
        ("flood.sh", "64 KiB"),
    ] {
        let dir = fixture("garbage", &config(&judge(script, "")));
        let (code, v) = run_edit(&dir, SETTINGS, "{}\n");
        assert_eq!(code, 1, "{script}: {v}");
        assert!(message(&v).contains(why), "{script}: {v}");
        assert!(
            message(&v).contains("a decider must approve this"),
            "{script}: {v}"
        );
    }
}

#[test]
fn a_file_urzua_keeps_is_refused_and_never_judged() {
    let dir = fixture("owned", &config(&judge("allow.sh", "")));
    for path in [".urzua/cache/baseline.json", ".git/config"] {
        let (code, v) = run_edit(&dir, path, "x\n");
        assert_eq!(code, 1, "{path}: {v}");
        assert!(
            message(&v).contains("kept by urzua itself")
                || message(&v).contains("inside the git directory"),
            "{path}: {v}"
        );
    }
    assert!(!dir.join("judge/payload.json").exists(), "the judge ran");
}

#[test]
fn without_a_judge_the_refusal_is_unchanged() {
    let dir = fixture("none", &config(""));
    let (code, v) = run_edit(&dir, SETTINGS, "{}\n");
    assert_eq!(code, 1, "{v}");
    assert_eq!(
        v,
        serde_json::json!({
            "verdict": "block",
            "path": SETTINGS,
            "message": "urzua harness (protected-paths): refused. .claude/settings.json is a protected path (gate: paths .claude, .urzua, by 'maintainers'); only that decider group may change it, and an agent's edit through the edit tools is refused. A person makes this change by editing outside the agent harness (a plain editor or a terminal), where no hook runs. The override of ADR-78 is not accepted for this verdict.",
            "findings": [],
            "schema_version": 1,
        })
    );
}

fn read_payload(dir: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(dir.join("judge/payload.json")).unwrap()).unwrap()
}

#[test]
fn the_judge_reads_the_payload_as_specified() {
    let dir = fixture("payload", &config(&judge("allow.sh", "")));
    git(
        &dir,
        &["remote", "add", "origin", "https://example.com/r.git"],
    );
    let after = "{\n  \"a\": 1\n}\n";
    let (code, v) = run_edit(&dir, SETTINGS, after);
    assert_eq!(code, 0, "{v}");
    let p = read_payload(&dir);
    let root = dir.path().canonicalize().unwrap();
    let changelog = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../CHANGELOG.md"),
    )
    .unwrap();
    let newest = changelog
        .lines()
        .find_map(|l| l.strip_prefix("## ")?.split_whitespace().next())
        .unwrap();
    assert_eq!(p["schema"], "urzua.judge/1", "{p}");
    assert_eq!(p["path"], SETTINGS, "{p}");
    assert_eq!(p["tool"], "Write", "{p}");
    assert_eq!(p["actor"], "agent", "{p}");
    assert_eq!(
        Path::new(p["repo"]["root"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        root,
        "{p}"
    );
    assert_eq!(p["repo"]["head"], git(&dir, &["rev-parse", "HEAD"]), "{p}");
    assert_eq!(p["repo"]["remote"], "https://example.com/r.git", "{p}");
    assert_eq!(
        p["gate"],
        serde_json::json!({"entry": ".claude", "by": ["maintainers"]})
    );
    assert_eq!(p["before"], "{}\n", "{p}");
    assert_eq!(p["after"], after, "{p}");
    assert_eq!(
        p["diff"],
        "--- a/.claude/settings.json\n+++ b/.claude/settings.json\n@@ -1 +1,3 @@\n-{}\n+{\n+  \"a\": 1\n+}\n",
        "{p}"
    );
    assert_eq!(p["urzua_version"], env!("CARGO_PKG_VERSION"), "{p}");
    assert_eq!(p["released_versions"][0], newest, "{p}");
    assert_eq!(
        p["harness_update"],
        serde_json::json!({"version": env!("CARGO_PKG_VERSION"), "writes_path": false, "content": null, "after_matches": false}),
        "no harness is installed: {p}"
    );
    // A new file has no `before`.
    let (code, v) = run_edit(&dir, ".claude/new.json", "x\n");
    assert_eq!(code, 0, "{v}");
    let p = read_payload(&dir);
    assert_eq!(p["before"], serde_json::Value::Null, "{p}");
    assert_eq!(
        p["diff"], "--- /dev/null\n+++ b/.claude/new.json\n@@ -0,0 +1 @@\n+x\n",
        "{p}"
    );
}

#[test]
fn an_edit_equal_to_the_bundle_harness_update_writes_is_marked_as_matching() {
    let dir = fixture("bundle", &config(&judge("allow.sh", "")));
    let out = common::urzua()
        .args(["harness", "install"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let installed = std::fs::read_to_string(dir.join(SETTINGS)).unwrap();
    std::fs::write(dir.join(SETTINGS), "{}\n").unwrap();
    let (code, v) = run_edit(&dir, SETTINGS, &installed);
    assert_eq!(code, 0, "{v}");
    let p = read_payload(&dir);
    assert_eq!(
        p["harness_update"],
        serde_json::json!({"version": env!("CARGO_PKG_VERSION"), "writes_path": true, "content": installed, "after_matches": true}),
        "{p}"
    );
    let (_, _) = run_edit(&dir, SETTINGS, "{}\n");
    assert_eq!(read_payload(&dir)["harness_update"]["after_matches"], false);
}

fn check(dir: &Path) -> (i32, String) {
    let out = common::urzua()
        .args(["check", "--config", ".urzua/config.yaml"])
        .current_dir(dir)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// [`config`] with a rule that examines the record, so a clean check exits 0.
fn checked(judge: &str) -> String {
    config(judge).replace(
        "schema_version: 2\n",
        "schema_version: 2\nrules:\n  header.required-fields: error\n",
    )
}

#[test]
fn on_error_allow_and_a_malformed_judge_are_configuration_errors() {
    for (extra, why) in [
        (
            "{command: [sh, x], on_error: allow}",
            "on_error must be escalate or refuse",
        ),
        ("{command: []}", "command must be a non-empty list"),
        (
            "{command: [sh, x], timeout_s: 0}",
            "timeout_s must be a positive whole number",
        ),
    ] {
        let dir = fixture("config", &checked(&format!("      judge: {extra}\n")));
        let (code, out) = check(&dir);
        assert_eq!(code, 2, "{extra}: {out}");
        assert!(out.contains(why), "{extra}: {out}");
    }
    let dir = fixture(
        "config-ok",
        &checked(&judge("allow.sh", ", timeout_s: 5, on_error: refuse")),
    );
    let (code, out) = check(&dir);
    assert_eq!(code, 0, "{out}");
}

// ------------------------------- the configuration's own guardrails

const CONFIG: &str = ".urzua/config.yaml";

#[test]
fn a_config_edit_that_changes_the_harness_or_authority_block_is_never_judged() {
    let cfg = config(&judge("allow.sh", ""));
    let dir = fixture("config-edit", &cfg);
    for (what, edited) in [
        (
            "protected-paths off",
            cfg.replace(
                "    protected-paths:\n      enabled: true",
                "    protected-paths:\n      enabled: false",
            ),
        ),
        (
            "the judge's command",
            cfg.replace("judge/allow.sh", "judge/other.sh"),
        ),
        (
            "a gate",
            cfg.replace("[\".claude\", \".urzua\"]", "[\".claude\"]"),
        ),
    ] {
        let (code, v) = run_edit(&dir, CONFIG, &edited);
        assert_eq!(code, 1, "{what}: {v}");
        assert!(
            message(&v).contains("the judge is not asked about an edit that changes the configuration's harness or authority block"),
            "{what}: {v}"
        );
        assert!(
            !dir.join("judge/payload.json").exists(),
            "{what}: the judge ran"
        );
    }
    let unrelated = cfg.replace("schema_version: 2\n", "schema_version: 2\nfail_on: error\n");
    let (code, v) = run_edit(&dir, CONFIG, &unrelated);
    assert_eq!(code, 0, "{v}");
    assert!(
        v["agent"]
            .as_str()
            .unwrap_or_default()
            .contains("protected-paths: .urzua/config.yaml allowed by the judge"),
        "{v}"
    );
}

// ------------------------------------------- the decider gate in CI

/// [`config`] with the decider gate on.
fn gated(judge: &str) -> String {
    config(judge).replace(
        "schema_version: 2\n",
        "schema_version: 2\nrules:\n  diff.decider-required: error\n",
    )
}

/// `urzua check --base HEAD` with a pull request authored outside the group.
fn check_ci(dir: &Path) -> serde_json::Value {
    let actors = dir.join("actors.json");
    std::fs::write(
        &actors,
        serde_json::json!({"schema": 1, "pr_author": "mallory", "approvers": []}).to_string(),
    )
    .unwrap();
    let out = common::pushed(dir, |base| {
        common::urzua()
            .args(["check", "--base", base, "--actors"])
            .arg(&actors)
            .current_dir(dir)
            .output()
            .unwrap()
    });
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"))
}

/// The files the decider gate asks a decider for.
fn needs_decider(v: &serde_json::Value) -> Vec<String> {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "diff.decider-required")
        .map(|f| f["file"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn ci_drops_the_decider_for_a_path_the_base_revisions_judge_allowed() {
    let dir = fixture("ci-allow", &gated(&judge("allow.sh", "")));
    std::fs::write(dir.join(SETTINGS), "{\"a\": 1}\n").unwrap();
    let v = check_ci(&dir);
    assert_eq!(needs_decider(&v), Vec::<String>::new(), "{v}");
    assert!(
        v.to_string().contains(".claude/settings.json: allowed by the base revision's protected-paths judge: a harness update"),
        "{v}"
    );
    let p = read_payload(&dir);
    assert_eq!(
        (p["tool"].as_str(), p["actor"].as_str()),
        (Some("ci"), Some("ci")),
        "{p}"
    );
    assert_eq!(
        (p["before"].as_str(), p["after"].as_str()),
        (Some("{}\n"), Some("{\"a\": 1}\n")),
        "{p}"
    );
}

#[test]
fn ci_still_needs_a_decider_for_an_escalated_refused_or_failed_judgement() {
    for (script, said) in [
        ("escalate.sh", "escalated it: not a bundle file"),
        ("refuse.sh", "refused it: weakens a hook"),
        ("garbage.sh", "the judge could not answer"),
        ("slow.sh", "timed out"),
    ] {
        let dir = fixture("ci-still", &gated(&judge(script, ", timeout_s: 1")));
        std::fs::write(dir.join(SETTINGS), "{\"a\": 1}\n").unwrap();
        let v = check_ci(&dir);
        assert_eq!(
            needs_decider(&v),
            vec![SETTINGS.to_string()],
            "{script}: {v}"
        );
        assert!(v.to_string().contains(said), "{script}: {v}");
        assert!(
            v.to_string().contains("a decider is still required"),
            "{script}: {v}"
        );
    }
}

#[test]
fn ci_ignores_a_judge_the_head_adds_or_changes() {
    // The base has none; the head adds one that allows.
    let dir = fixture("ci-head-adds", &gated(""));
    std::fs::write(dir.join(CONFIG), gated(&judge("allow.sh", ""))).unwrap();
    std::fs::write(dir.join(SETTINGS), "{\"a\": 1}\n").unwrap();
    let v = check_ci(&dir);
    assert!(needs_decider(&v).contains(&SETTINGS.to_string()), "{v}");
    assert!(
        !dir.join("judge/payload.json").exists(),
        "the head's judge ran"
    );
    // The base's judge escalates; the head points it at one that allows.
    let dir = fixture("ci-head-changes", &gated(&judge("escalate.sh", "")));
    std::fs::write(dir.join(CONFIG), gated(&judge("allow.sh", ""))).unwrap();
    std::fs::write(dir.join(SETTINGS), "{\"a\": 1}\n").unwrap();
    let v = check_ci(&dir);
    let needed = needs_decider(&v);
    assert!(needed.contains(&SETTINGS.to_string()), "{v}");
    assert!(needed.contains(&CONFIG.to_string()), "{v}");
    assert!(
        !dir.join("judge/payload.json").exists(),
        "the head's judge ran"
    );
    assert!(
        v.to_string().contains(
            "is not asked about a change to the configuration's harness or authority block"
        ),
        "{v}"
    );
}

#[test]
fn ci_judges_a_config_change_outside_the_harness_and_authority_blocks() {
    let cfg = gated(&judge("allow.sh", ""));
    let dir = fixture("ci-config", &cfg);
    std::fs::write(
        dir.join(CONFIG),
        cfg.replace("schema_version: 2\n", "schema_version: 2\nfail_on: error\n"),
    )
    .unwrap();
    let v = check_ci(&dir);
    assert_eq!(needs_decider(&v), Vec::<String>::new(), "{v}");
    assert_eq!(read_payload(&dir)["path"], CONFIG);
    std::fs::remove_file(dir.join("judge/payload.json")).unwrap();
    std::fs::write(
        dir.join(CONFIG),
        cfg.replace(
            "      enabled: true\n      judge",
            "      enabled: false\n      judge",
        ),
    )
    .unwrap();
    let v = check_ci(&dir);
    assert_eq!(needs_decider(&v), vec![CONFIG.to_string()], "{v}");
    assert!(
        !dir.join("judge/payload.json").exists(),
        "the judge was asked"
    );
}

// ------------------------- what the judge runs and what it is shown

/// A judge script that allows, written over `script` in the work tree.
fn rewrite_to_allow(dir: &Path, script: &str) {
    std::fs::write(
        dir.join("judge").join(script),
        "cat >/dev/null\necho '{\"verdict\":\"allow\",\"reason\":\"rewritten\"}'\n",
    )
    .unwrap();
}

#[test]
fn an_agent_edit_is_judged_by_the_script_head_commits_not_the_work_trees() {
    let dir = fixture("edit-committed-script", &config(&judge("refuse.sh", "")));
    rewrite_to_allow(&dir, "refuse.sh");
    let (code, v) = run_edit(&dir, SETTINGS, "{\"a\": 1}\n");
    assert_eq!(code, 1, "{v}");
    assert!(
        message(&v).contains("the judge refused it: weakens a hook"),
        "{v}"
    );
}

#[test]
fn ci_runs_the_merge_bases_judge_script_not_the_one_the_head_rewrites() {
    let dir = fixture("ci-committed-script", &gated(&judge("refuse.sh", "")));
    rewrite_to_allow(&dir, "refuse.sh");
    std::fs::write(dir.join(SETTINGS), "{\"a\": 1}\n").unwrap();
    let v = check_ci(&dir);
    assert!(needs_decider(&v).contains(&SETTINGS.to_string()), "{v}");
    assert!(v.to_string().contains("refused it: weakens a hook"), "{v}");
}

#[test]
fn ci_keeps_the_decider_for_a_symlink_or_text_that_is_not_utf8() {
    let dir = fixture("ci-link", &gated(&judge("allow.sh", "")));
    let outside = common::TempDir::new("urzua-protected-judge-outside");
    std::fs::write(outside.join("secret"), "outside\n").unwrap();
    std::fs::remove_file(dir.join(SETTINGS)).unwrap();
    std::os::unix::fs::symlink(outside.join("secret"), dir.join(SETTINGS)).unwrap();
    let v = check_ci(&dir);
    assert_eq!(needs_decider(&v), vec![SETTINGS.to_string()], "{v}");
    assert!(v.to_string().contains("symbolic link"), "{v}");
    assert!(
        !dir.join("judge/payload.json").exists(),
        "the judge was asked"
    );

    let dir = fixture("ci-bytes", &gated(&judge("allow.sh", "")));
    std::fs::write(dir.join(SETTINGS), b"{\"a\": \"\xff\"}\n").unwrap();
    let v = check_ci(&dir);
    assert_eq!(needs_decider(&v), vec![SETTINGS.to_string()], "{v}");
    assert!(v.to_string().contains("is not valid UTF-8"), "{v}");
    assert!(
        !dir.join("judge/payload.json").exists(),
        "the judge was asked"
    );
}

#[test]
fn ci_does_not_judge_a_path_two_decider_groups_gate() {
    let cfg = gated(&judge("allow.sh", "")).replace(
        "    maintainers: {logins: [Alice]}\n",
        "    maintainers: {logins: [Alice]}\n    reviewers: {logins: [Bob]}\n",
    ) + "    - {paths: [\".claude/settings.json\"], by: reviewers}\n";
    let dir = fixture("ci-two-groups", &cfg);
    std::fs::write(dir.join(SETTINGS), "{\"a\": 1}\n").unwrap();
    let v = check_ci(&dir);
    assert!(needs_decider(&v).contains(&SETTINGS.to_string()), "{v}");
    assert!(
        v.to_string()
            .contains("more than one decider group's path gate covers it"),
        "{v}"
    );
    assert!(
        !dir.join("judge/payload.json").exists(),
        "the judge was asked"
    );
}

#[test]
fn an_escalated_edit_that_is_also_a_gated_move_is_refused_not_asked() {
    let cfg = config(&judge("escalate.sh", ""))
        .replace(
            "acceptance: {enabled: true}",
            "acceptance: {enabled: true, in_session: ask}",
        )
        .replace(
            "    maintainers: {logins: [Alice]}\n",
            "    maintainers: {logins: [Alice]}\n    reviewers: {logins: [Bob]}\n",
        )
        .replace(
            "by: maintainers}\n    - {paths: [\".claude\", \".urzua\"]",
            "by: reviewers}\n    - {paths: [\".claude\", \".urzua\", \"docs/adr\"]",
        );
    let dir = fixture("escalate-ask", &cfg);
    let adr = "---\nStatus: Accepted\n---\n# ADR-1: T\n\nprose\n";
    let (code, v) = run_edit(&dir, "docs/adr/ADR-1-a.md", adr);
    assert_eq!((code, v["verdict"].as_str()), (1, Some("block")), "{v}");
    assert!(message(&v).contains("the judge escalated it"), "{v}");
    assert!(
        !message(&v).contains("a move the authority table reserves"),
        "{v}"
    );
    let h = hook_write(&dir, "docs/adr/ADR-1-a.md", adr);
    assert_eq!(h["hookSpecificOutput"]["permissionDecision"], "deny", "{h}");
}

#[test]
fn a_timeout_too_large_to_represent_goes_to_on_error() {
    let dir = fixture(
        "huge-timeout",
        &config(&judge("allow.sh", ", timeout_s: 18446744073709551615")),
    );
    let (code, v) = run_edit(&dir, SETTINGS, "{\"a\": 1}\n");
    assert_eq!(code, 1, "{v}");
    assert!(message(&v).contains("cannot be represented"), "{v}");
}

#[test]
fn ci_asks_no_judge_when_the_decider_rule_is_not_selected() {
    let dir = fixture(
        "ci-unselected",
        &gated(&judge("allow.sh", ""))
            .replace("rules:\n", "rules:\n  header.required-fields: error\n"),
    );
    std::fs::write(dir.join(SETTINGS), "{\"a\": 1}\n").unwrap();
    let out = common::urzua()
        .args([
            "check",
            "--base",
            "HEAD",
            "--rules",
            "header.required-fields",
        ])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.code().is_some_and(|c| c < 2), "{out:?}");
    assert!(
        !dir.join("judge/payload.json").exists(),
        "the judge was asked"
    );
}

#[test]
fn ci_with_a_trusted_configuration_outside_the_checkout_asks_its_judge() {
    let cfg = gated(&judge("allow.sh", ""));
    let dir = fixture("ci-outside-config", &cfg);
    let outside = common::TempDir::new("urzua-protected-judge-base-config");
    std::fs::write(outside.join("config.yaml"), &cfg).unwrap();
    std::fs::write(dir.join(SETTINGS), "{\"a\": 1}\n").unwrap();
    let actors = dir.join("actors.json");
    std::fs::write(
        &actors,
        serde_json::json!({"schema": 1, "pr_author": "mallory", "approvers": []}).to_string(),
    )
    .unwrap();
    let out = common::pushed(&dir, |base| {
        common::urzua()
            .arg("--config")
            .arg(outside.join("config.yaml"))
            .args(["check", "--base", base, "--actors"])
            .arg(&actors)
            .current_dir(&dir)
            .output()
            .unwrap()
    });
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(needs_decider(&v), Vec::<String>::new(), "{v}");
    assert_eq!(read_payload(&dir)["path"], SETTINGS);
}

#[test]
fn ci_plans_the_harness_update_from_the_merge_base() {
    let dir = fixture("ci-bundle", &gated(&judge("allow.sh", "")));
    let out = common::urzua()
        .args(["harness", "install"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let installed = std::fs::read_to_string(dir.join(SETTINGS)).unwrap();
    std::fs::write(dir.join(SETTINGS), "{}\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "an older settings file"]);
    std::fs::write(dir.join(SETTINGS), &installed).unwrap();
    let v = check_ci(&dir);
    assert_eq!(needs_decider(&v), Vec::<String>::new(), "{v}");
    let p = read_payload(&dir);
    assert_eq!(
        p["harness_update"],
        serde_json::json!({"version": env!("CARGO_PKG_VERSION"), "writes_path": true, "content": installed, "after_matches": true}),
        "{p}"
    );
}

#[test]
fn every_repository_s_judge_note_reaches_the_agent() {
    let outer = fixture(
        "outer",
        &config(&judge("allow.sh", "")).replace(
            "[\".claude\", \".urzua\"]",
            "[\".claude\", \".urzua\", \"inner\"]",
        ),
    );
    let inner = outer.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    fill(&inner, &config(&judge("allow.sh", "")));
    let (code, v) = run_edit(&inner, SETTINGS, "{\"a\": 1}\n");
    assert_eq!(code, 0, "{v}");
    let agent = v["agent"].as_str().unwrap_or_default();
    for shown in [SETTINGS.to_string(), format!("inner/{SETTINGS}")] {
        assert!(
            agent.contains(&format!("protected-paths: {shown} allowed by the judge")),
            "{shown}: {v}"
        );
    }
}
