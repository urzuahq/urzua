//! A session with no urzua configuration at or above its directory,
//! `CLAUDE_PROJECT_DIR` or a path the call names is ungoverned (`ADR-107` item
//! 6): every installed hook command lets the call through and prints nothing
//! on stdout or stderr, whether urzua is on PATH or not.

mod common;

use std::path::Path;
use std::process::{Command, Stdio};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// The installed command for each event, from an install in a scratch
/// repository that is then left behind.
fn commands() -> Vec<(String, String)> {
    let gov = common::TempDir::new("urzua-ungoverned-install");
    git(&gov, &["init", "-q"]);
    std::fs::create_dir_all(gov.join(".urzua")).unwrap();
    std::fs::write(
        gov.join(".urzua/config.yaml"),
        "schema_version: 2\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\nharness:\n  adapters: [claude-code]\n  guardrails:\n    editor-hook: {enabled: true}\n    post-command: {enabled: true}\n",
    )
    .unwrap();
    let out = common::urzua()
        .args(["harness", "install"])
        .current_dir(&gov)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let s: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(gov.join(".claude/settings.json")).unwrap())
            .unwrap();
    let mut all = Vec::new();
    for (event, groups) in s["hooks"].as_object().unwrap() {
        for g in groups.as_array().unwrap() {
            all.push((
                format!("{event} {}", g["matcher"].as_str().unwrap_or("")),
                g["hooks"][0]["command"].as_str().unwrap().to_string(),
            ));
        }
    }
    all
}

fn tools(with_urzua: bool) -> common::TempDir {
    let dir = common::TempDir::new("urzua-ungoverned-path");
    for tool in ["sh", "dirname", "cat", "tr", "wc", "awk", "git"] {
        let found = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|d| d.join(tool))
            .find(|p| p.is_file())
            .unwrap();
        std::os::unix::fs::symlink(found, dir.join(tool)).unwrap();
    }
    if with_urzua {
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_urzua"), dir.join("urzua")).unwrap();
    }
    dir
}

#[test]
fn a_session_with_no_configuration_is_silent_with_the_binary_and_without_it() {
    let cmds = commands();
    let free = common::TempDir::new("urzua-ungoverned-session");
    git(&free, &["init", "-q"]);
    let d = free.to_string_lossy().to_string();
    let payloads = [
        serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "Write", "cwd": d, "tool_input": {"file_path": format!("{d}/a.txt"), "content": "x"}}),
        serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "mcp__fs__write_file", "cwd": d, "tool_input": {"path": format!("{d}/a.txt"), "content": "x"}}),
        serde_json::json!({"hook_event_name": "PostToolUse", "tool_name": "Bash", "cwd": d, "tool_input": {"command": "true"}}),
        serde_json::json!({"hook_event_name": "SessionStart", "cwd": d}),
    ];
    for with_urzua in [true, false] {
        let path = tools(with_urzua);
        for (event, cmd) in &cmds {
            for payload in &payloads {
                let mut child = Command::new(path.join("sh"))
                    .args(["-c", cmd])
                    .current_dir(&free)
                    .env_clear()
                    .env("PATH", path.path())
                    .env("HOME", free.path())
                    .env("CLAUDE_PROJECT_DIR", free.path())
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .unwrap();
                common::write_stdin(&mut child, &payload.to_string());
                let out = child.wait_with_output().unwrap();
                let what = format!("{event} with_urzua={with_urzua} {payload}");
                assert_eq!(out.status.code(), Some(0), "{what}: {out:?}");
                assert!(
                    out.stdout.is_empty() && out.stderr.is_empty(),
                    "{what}: {out:?}"
                );
            }
        }
    }
}
