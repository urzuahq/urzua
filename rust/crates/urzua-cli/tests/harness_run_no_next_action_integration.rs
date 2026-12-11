//! MILE-372: `urzua harness run` prints its verdict without the four
//! `next_action` keys, on every event.

mod common;

use std::process::Stdio;

const KEYS: [&str; 4] = [
    "next_action",
    "next_action_argv",
    "next_action_reason",
    "next_action_inputs",
];

fn run_event(dir: &std::path::Path, event: &str, stdin: &str) -> serde_json::Value {
    let mut c = common::urzua();
    c.args(["harness", "run", event])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    common::write_stdin(&mut child, stdin);
    let out = child.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{event}: stdout is not JSON ({e}): {out:?}"))
}

#[test]
fn every_harness_run_event_prints_its_verdict_without_next_action_keys() {
    let dir = common::TempDir::new("urzua-run-no-next-action");
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), "schema_version: 2\n").unwrap();
    let request = serde_json::json!({
        "event": "x", "tool": "Bash", "paths": [], "actor": "agent",
        "cwd": dir.to_string_lossy(),
    })
    .to_string();
    for event in [
        "edit",
        "session-start",
        "post-command",
        "question",
        "answer",
    ] {
        for stdin in [request.as_str(), "not json"] {
            let v = run_event(&dir, event, stdin);
            assert!(v.get("verdict").is_some(), "{event}: a verdict: {v}");
            for key in KEYS {
                assert!(v.get(key).is_none(), "{event}: `{key}` must be absent: {v}");
            }
        }
    }
}

#[test]
fn session_start_for_an_ungoverned_project_dir_prints_no_next_action_keys() {
    let dir = common::TempDir::new("urzua-run-no-next-action-ungoverned");
    let request = serde_json::json!({
        "event": "session-start", "paths": [], "actor": "agent",
        "cwd": dir.to_string_lossy(), "project_dir": dir.to_string_lossy(),
    })
    .to_string();
    let v = run_event(&dir, "session-start", &request);
    assert_eq!(v["verdict"], "allow", "{v}");
    for key in KEYS {
        assert!(v.get(key).is_none(), "`{key}` must be absent: {v}");
    }
}
