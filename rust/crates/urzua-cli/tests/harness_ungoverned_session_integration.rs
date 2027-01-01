//! A session with no urzua configuration at or above its directory, the
//! project directory or the file it edits is ungoverned (`ADR-107` item 6):
//! the installed editor hook lets the call through and prints nothing on
//! stdout or stderr, with urzua on `PATH` and without it. The command run is
//! the one `urzua harness install` writes, and urzua is this build.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const GOVERNED: &str = "schema_version: 2\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    header_shape: yaml-frontmatter\n    required_fields: [\"Status\"]\nrules:\n  header.required-fields: error\nharness:\n  adapters: [claude-code]\n  guardrails:\n    editor-hook: {enabled: true}\n";

fn repo(name: &str, config: Option<&str>) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-ungoverned-{name}"));
    common::git(&dir, &["init", "-q"]);
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    if let Some(c) = config {
        std::fs::create_dir_all(dir.join(".urzua")).unwrap();
        std::fs::write(dir.join(".urzua/config.yaml"), c).unwrap();
    }
    dir
}

fn edit_command() -> String {
    let dir = repo("install", Some(GOVERNED));
    let out = common::urzua()
        .args(["harness", "install"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let settings: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join(".claude/settings.json")).unwrap())
            .unwrap();
    settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .to_string()
}

/// A `PATH` holding only the tools the command uses, and this build as
/// `urzua` when `present`.
fn tools(present: bool) -> common::TempDir {
    let dir = common::TempDir::new("urzua-ungoverned-path");
    for tool in ["sh", "git", "cat", "dirname"] {
        let found: PathBuf = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|d| d.join(tool))
            .find(|p| p.is_file())
            .unwrap_or_else(|| panic!("{tool} must be installed"));
        std::os::unix::fs::symlink(found, dir.join(tool)).unwrap();
    }
    if present {
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_urzua"), dir.join("urzua")).unwrap();
    }
    dir
}

/// The command as the host runs it: in `cwd`, with `project` as the project
/// directory, for a write of a broken record under `target`.
fn write(cmd: &str, present: bool, cwd: &Path, project: Option<&Path>, target: &Path) -> Output {
    let path = tools(present);
    let payload = serde_json::json!({
        "hook_event_name": "PreToolUse", "session_id": "s", "tool_name": "Write",
        "cwd": cwd.to_string_lossy(),
        "tool_input": {
            "file_path": target.join("docs/adr/ADR-1-a.md").to_string_lossy(),
            "content": "---\nDate: 2026-01-01\n---\n# A\n",
        },
    });
    let mut c = Command::new("/bin/sh");
    c.args(["-c", cmd])
        .current_dir(cwd)
        .env_clear()
        .env("PATH", path.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(p) = project {
        c.env("CLAUDE_PROJECT_DIR", p);
    }
    let mut child = c.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn assert_silent(out: &Output, what: &str) {
    assert_eq!(out.status.code(), Some(0), "{what}: {out:?}");
    assert!(out.stdout.is_empty(), "{what}: {out:?}");
    assert!(out.stderr.is_empty(), "{what}: {out:?}");
}

fn assert_speaks(out: &Output, what: &str) {
    assert_eq!(out.status.code(), Some(0), "{what}: {out:?}");
    assert!(!out.stdout.is_empty(), "{what}: {out:?}");
}

#[test]
fn an_ungoverned_session_is_silent_with_urzua_present() {
    let cmd = edit_command();
    let (none, other) = (repo("none", None), repo("other", None));
    for project in [None, Some(none.path()), Some(other.path())] {
        for target in [&none, &other] {
            let out = write(&cmd, true, &none, project, target);
            assert_silent(&out, &format!("project {project:?}"));
        }
    }
    let governed = repo("governed", Some(GOVERNED));
    for (place, cwd, project, target) in [
        ("session", &governed, None, &governed),
        ("project", &none, Some(governed.path()), &governed),
        ("target", &none, None, &governed),
    ] {
        assert_speaks(&write(&cmd, true, cwd, project, target), place);
    }
}

#[test]
fn an_ungoverned_session_is_silent_with_urzua_absent() {
    let cmd = edit_command();
    let (none, other) = (repo("none", None), repo("other", None));
    for project in [None, Some(none.path()), Some(other.path())] {
        for target in [&none, &other] {
            let out = write(&cmd, false, &none, project, target);
            assert_silent(&out, &format!("project {project:?}"));
        }
    }
    let governed = repo("governed", Some(GOVERNED));
    for (place, cwd, project) in [
        ("session", &governed, None),
        ("project", &none, Some(governed.path())),
    ] {
        assert_speaks(&write(&cmd, false, cwd, project, &governed), place);
    }
}
