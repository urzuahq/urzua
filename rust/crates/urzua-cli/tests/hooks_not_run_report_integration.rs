//! A git hook that cannot get a verdict from urzua prints the agent CLI
//! contract's `not-run` report, one JSON object on stderr and nothing else,
//! and lets the commit through (`ADR-114` item 1, `MILE-417`): the installed
//! block, the line `install` prints for a hook it will not write, the
//! pre-commit framework entry and `hooks run` itself, with urzua missing and
//! with a urzua that dies without a report.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

const CONFIG: &str = "schema_version: 2\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n";

fn fixture(name: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-not-run-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    std::fs::write(dir.join("docs/adr/ADR-1-a.md"), "# A\n").unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "--no-verify", "-m", "fixture"]);
    dir
}

fn write_exec(path: &Path, content: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A urzua that exits without a report.
fn dying(dir: &Path) -> String {
    let path = dir.join("dying-urzua");
    write_exec(&path, "#!/bin/sh\nexit 70\n");
    path.to_string_lossy().into_owned()
}

fn urzua_installed_system_wide() -> bool {
    Path::new("/usr/bin/urzua").exists() || Path::new("/bin/urzua").exists()
}

/// stderr is exactly one `not-run` report of kind `environment`, whose error
/// says the records were not checked; the command succeeded.
fn assert_reports_not_run(out: &Output, what: &str) {
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{what}: {out:?}");
    let mut docs = serde_json::Deserializer::from_str(&stderr).into_iter::<serde_json::Value>();
    let report = docs
        .next()
        .unwrap_or_else(|| panic!("{what}: no report: {stderr}"))
        .unwrap_or_else(|e| panic!("{what}: {e}: {stderr}"));
    assert!(
        docs.next().is_none(),
        "{what}: more than the report: {stderr}"
    );
    assert_eq!(report["status"], "not-run", "{what}: {report}");
    assert_eq!(
        report["error_kinds"],
        serde_json::json!(["environment"]),
        "{what}"
    );
    assert!(report["next_action"].is_null(), "{what}: {report}");
    assert!(
        report["error"].as_str().unwrap().contains("NOT checked"),
        "{what}: {report}"
    );
}

fn stage(dir: &Path, n: u32) {
    std::fs::write(dir.join(format!("docs/adr/ADR-{n}-x.md")), "# X\n").unwrap();
    common::git(dir, &["add", "-A"]);
}

fn commit(dir: &Path, bin: Option<&str>) -> Output {
    let mut c = common::isolated_git();
    c.args(["commit", "-q", "-m", "x"])
        .env("PATH", "/usr/bin:/bin")
        .current_dir(dir);
    match bin {
        Some(b) => c.env("URZUA_BIN", b),
        None => c.env_remove("URZUA_BIN"),
    };
    c.output().unwrap()
}

#[test]
fn the_installed_hook_reports_not_run_and_commits_without_urzua_or_when_it_dies() {
    if urzua_installed_system_wide() {
        return;
    }
    let dir = fixture("block");
    let out = common::urzua()
        .args(["hooks", "install"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    stage(&dir, 2);
    assert_reports_not_run(&commit(&dir, None), "missing");
    let tools = common::TempDir::new("urzua-not-run-dying");
    stage(&dir, 3);
    assert_reports_not_run(&commit(&dir, Some(&dying(&tools))), "dying");
}

fn push(dir: &Path, remote: &Path, branch: &str, bin: Option<&str>) -> Output {
    let mut c = common::isolated_git();
    c.args(["push", "-q", remote.to_str().unwrap()])
        .arg(format!("HEAD:refs/heads/{branch}"))
        .env("PATH", "/usr/bin:/bin")
        .current_dir(dir);
    match bin {
        Some(b) => c.env("URZUA_BIN", b),
        None => c.env_remove("URZUA_BIN"),
    };
    c.output().unwrap()
}

fn has_branch(remote: &Path, branch: &str) -> bool {
    common::isolated_git()
        .args(["show-ref", "--verify", "--quiet"])
        .arg(format!("refs/heads/{branch}"))
        .current_dir(remote)
        .status()
        .unwrap()
        .success()
}

#[test]
fn the_installed_pre_push_hook_reports_not_run_and_pushes_without_urzua_or_when_it_dies() {
    if urzua_installed_system_wide() {
        return;
    }
    let dir = fixture("push");
    let remote = common::TempDir::new("urzua-not-run-push-remote");
    common::git(&remote, &["init", "-q", "--bare"]);
    let out = common::urzua()
        .args(["hooks", "install"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let tools = common::TempDir::new("urzua-not-run-push-tools");
    let blocking = tools.join("blocking-urzua");
    write_exec(&blocking, "#!/bin/sh\nexit 1\n");

    let refused = push(&dir, &remote, "blocked", blocking.to_str());
    assert!(!refused.status.success(), "{refused:?}");
    assert!(!has_branch(&remote, "blocked"));

    assert_reports_not_run(&push(&dir, &remote, "missing", None), "missing");
    assert!(has_branch(&remote, "missing"));
    assert_reports_not_run(&push(&dir, &remote, "dying", Some(&dying(&tools))), "dying");
    assert!(has_branch(&remote, "dying"));
}

#[test]
fn the_printed_line_for_a_hook_urzua_will_not_write_reports_not_run() {
    if urzua_installed_system_wide() {
        return;
    }
    let dir = fixture("line");
    let outside = common::TempDir::new("urzua-not-run-outside");
    common::git(
        &dir,
        &["config", "core.hooksPath", outside.to_str().unwrap()],
    );
    let out = common::urzua()
        .args(["hooks", "install"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let problem = report["problems"][0].as_str().unwrap().to_string();
    let line = problem.split("to run urzua from it: ").nth(1).unwrap();
    write_exec(&outside.join("pre-commit"), &format!("#!/bin/sh\n{line}\n"));
    stage(&dir, 2);
    assert_reports_not_run(&commit(&dir, None), "missing");
    let tools = common::TempDir::new("urzua-not-run-line-dying");
    stage(&dir, 3);
    assert_reports_not_run(&commit(&dir, Some(&dying(&tools))), "dying");
}

#[test]
fn the_framework_entry_reports_not_run_without_urzua_or_when_it_dies() {
    let dir = fixture("framework");
    std::fs::write(dir.join(".pre-commit-config.yaml"), "repos:\n").unwrap();
    let out = common::urzua()
        .args(["hooks", "install", "--write-config"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let text = std::fs::read_to_string(dir.join(".pre-commit-config.yaml")).unwrap();
    let doc: yaml_serde::Value = yaml_serde::from_str(&text).unwrap();
    let entry = doc["repos"][0]["hooks"][0]["entry"].as_str().unwrap();
    let script = entry
        .strip_prefix("sh -c '")
        .and_then(|e| e.strip_suffix('\''))
        .unwrap()
        .replace("'\\''", "'");
    let tools = common::TempDir::new("urzua-not-run-fw-dying");
    let die = dying(&tools);
    for bin in [None, Some(die.as_str())] {
        let mut c = Command::new("sh");
        c.args(["-c", &script])
            .env("PATH", "/usr/bin:/bin")
            .current_dir(&dir);
        match bin {
            Some(b) => c.env("URZUA_BIN", b),
            None if urzua_installed_system_wide() => continue,
            None => c.env_remove("URZUA_BIN"),
        };
        assert_reports_not_run(&c.output().unwrap(), &format!("{bin:?}"));
    }
}

#[test]
fn hooks_run_that_cannot_read_the_configuration_reports_not_run_and_exits_0() {
    let dir = fixture("run");
    std::fs::write(dir.join(".urzua/config.yaml"), "bogus: [\n").unwrap();
    let out = common::urzua()
        .args(["hooks", "run", "pre-commit"])
        .env("URZUA_HOOKS_ON_NOT_RUN", "block")
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_reports_not_run(&out, "unreadable configuration");
}
