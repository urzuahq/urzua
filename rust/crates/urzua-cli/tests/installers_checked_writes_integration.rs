//! `harness install|update|uninstall` and `hooks install|uninstall` judge every
//! file they write or remove, all of them before the first, through the check
//! every other command writes through.
//!
//! Verifies: SPEC-8
#![cfg(unix)]

mod common;

use std::collections::BTreeMap;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const CONFIG: &str = ".urzua/config.yaml";
const LOCK: &str = ".urzua/harness.lock";
const SETTINGS: &str = ".claude/settings.json";
const TYPES: &str = "schema_version: 2
record_types:
  adr:
    dir: docs/adr
    prefix: ADR
    header_shape: yaml-frontmatter
    required_fields: [Status]
";
const HARNESS: &str = "harness:
  adapters: [claude-code]
  instructions_file: AGENTS.md
";

fn repo(config: &str, gate: &[&str]) -> common::TempDir {
    let dir = common::TempDir::new("urzua-installers");
    for d in [".urzua", "docs/adr", "shared"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join("AGENTS.md"), "# Agents\n").unwrap();
    std::fs::write(dir.join(CONFIG), format!("{TYPES}{config}")).unwrap();
    if !gate.is_empty() {
        common::gate_paths(&dir, gate);
    }
    common::git(&dir, &["init", "-q"]);
    dir
}

fn run_with(mut command: std::process::Command, dir: &Path, args: &[&str]) -> (i32, String) {
    let out = command.args(args).current_dir(dir).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (out.status.code().unwrap(), text)
}

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    run_with(common::urzua(), dir, args)
}

fn run_as(login: &str, actor: &str, dir: &Path, args: &[&str]) -> (i32, String) {
    let gh = common::gh_login_dir(login);
    let args = [args, &["--actor", actor]].concat();
    run_with(common::urzua_as(&gh), dir, &args)
}

/// Every file under `dir` but git's objects, and git's own configuration.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(d) = pending.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            let kind = std::fs::symlink_metadata(&path).unwrap().file_type();
            if kind.is_dir() && !path.ends_with(".git/objects") && !path.ends_with("cache") {
                pending.push(path);
            } else if kind.is_file() {
                out.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    out
}

/// `args` is refused for everybody but a person in the group, and changes nothing
/// until that person runs it.
fn only_a_decider_passes(dir: &Path, case: &str, args: &[&str]) {
    let before = files(dir);
    let refused = [
        run(dir, args),
        run_as("lead", "agent", dir, args),
        run_as("other", "human", dir, args),
        run(dir, &[args, &["--dry-run"]].concat()),
    ];
    for (code, out) in refused {
        assert_eq!(code, 2, "{case}: {out}");
        assert!(out.contains("path gate"), "{case}: {out}");
        assert!(out.contains("--actor human"), "{case}: {out}");
        for done in [
            "created", "merged", "written", "updated", "removed", "extended", "pointed",
        ] {
            assert!(
                !out.contains(&format!("\"state\": \"{done}\"")),
                "{case}: {out}"
            );
            assert!(
                !out.contains(&format!("\"state\":\"{done}\"")),
                "{case}: {out}"
            );
        }
        assert!(files(dir) == before, "{case} changed a file: {out}");
    }
    let (code, out) = run_as("lead", "human", dir, args);
    assert_eq!(code, 0, "{case}: {out}");
    assert!(files(dir) != before, "{case} changed nothing: {out}");
}

/// A file of each kind the harness installer writes, and a folder that holds two.
const HARNESS_FILES: &[&str] = &[
    ".claude/commands/adr.md",
    SETTINGS,
    "AGENTS.md",
    LOCK,
    ".claude",
];

const INSTALL: &[&str] = &["harness", "install"];
const UPDATE: &[&str] = &["harness", "update"];
const UNINSTALL: &[&str] = &["harness", "uninstall"];

/// Puts the gate in once the harness is installed.
fn installed(gate: &str) -> common::TempDir {
    let dir = repo(HARNESS, &[]);
    let (code, out) = run(&dir, INSTALL);
    assert_eq!(code, 0, "{out}");
    common::gate_paths(&dir, &[gate]);
    dir
}

/// Makes every file of the harness older than the bundle, each still as its lock says.
fn age(dir: &Path) {
    let text = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap();
    let mut lock: serde_json::Value = serde_json::from_str(&text(LOCK)).unwrap();
    lock["bundle_version"] = "0.0.1".into();
    std::fs::write(
        dir.join(LOCK),
        serde_json::to_string_pretty(&lock).unwrap() + "\n",
    )
    .unwrap();
    std::fs::write(dir.join("AGENTS.md"), "# Agents\n").unwrap();
    std::fs::write(dir.join(SETTINGS), "{}\n").unwrap();
    std::fs::remove_file(dir.join(".claude/commands/adr.md")).unwrap();
}

#[test]
fn harness_install_judges_each_file_before_it_writes_one() {
    for gate in HARNESS_FILES {
        only_a_decider_passes(&repo(HARNESS, &[gate]), &format!("install {gate}"), INSTALL);
    }
    for gate in [&["elsewhere"][..], &[]] {
        let dir = repo(HARNESS, gate);
        let (code, out) = run(&dir, INSTALL);
        assert_eq!(code, 0, "{gate:?}: {out}");
        assert!(dir.join(LOCK).is_file());
    }
}

#[test]
fn harness_update_judges_each_file_before_it_writes_one() {
    for gate in HARNESS_FILES {
        let dir = installed(gate);
        age(&dir);
        only_a_decider_passes(&dir, &format!("update {gate}"), UPDATE);
    }
    let dir = installed("elsewhere");
    age(&dir);
    let (code, out) = run(&dir, UPDATE);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn harness_uninstall_judges_each_file_before_it_removes_one() {
    for gate in HARNESS_FILES {
        let dir = installed(gate);
        only_a_decider_passes(&dir, &format!("uninstall {gate}"), UNINSTALL);
        assert!(!dir.join(LOCK).exists(), "{gate}");
    }
    let dir = installed("elsewhere");
    let (code, out) = run(&dir, UNINSTALL);
    assert_eq!(code, 0, "{out}");
}

/// A release bumps the version the lock records and runs `harness update` with
/// nobody there to attest: only a file whose text changes is a write.
#[test]
fn a_file_that_keeps_its_text_is_not_judged() {
    let dir = installed(".claude");
    for args in [INSTALL, UPDATE] {
        let (code, out) = run(&dir, args);
        assert_eq!(code, 0, "{args:?}: {out}");
    }
    let lock = std::fs::read_to_string(dir.join(LOCK)).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    assert!(lock.contains(version));
    std::fs::write(dir.join(LOCK), lock.replace(version, "0.0.1")).unwrap();
    let (code, out) = run(&dir, UPDATE);
    assert_eq!(code, 0, "{out}");
    assert_eq!(std::fs::read_to_string(dir.join(LOCK)).unwrap(), lock);

    let dir = installed(LOCK);
    let (code, out) = run(&dir, UPDATE);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_harness_installer_meets_the_default_configuration_under_another_one() {
    for (gate, want) in [(SETTINGS, 2), ("elsewhere", 0)] {
        let dir = repo(HARNESS, &[]);
        std::fs::copy(dir.join(CONFIG), dir.join("loose.yaml")).unwrap();
        common::gate_paths(&dir, &[gate]);
        let (code, out) = run(&dir, &["--config", "loose.yaml", "harness", "install"]);
        assert_eq!(code, want, "{gate}: {out}");
        assert_eq!(dir.join(LOCK).exists(), want == 0, "{gate}: {out}");
    }
}

#[test]
fn the_harness_installer_judges_where_a_link_leads() {
    for (gate, want) in [("shared", 2), ("elsewhere", 0)] {
        let dir = repo(HARNESS, &[gate]);
        std::fs::create_dir(dir.join(".claude")).unwrap();
        std::fs::write(dir.join("shared/s.json"), "{}\n").unwrap();
        symlink("../shared/s.json", dir.join(SETTINGS)).unwrap();
        let before = files(&dir);
        let (code, out) = run(&dir, INSTALL);
        assert_eq!(code, want, "{gate}: {out}");
        assert_eq!(files(&dir) == before, want == 2, "{gate}: {out}");
        assert!(dir.join(SETTINGS).is_symlink());
    }
    let outside = common::TempDir::new("urzua-installers-out");
    let dir = repo(HARNESS, &[]);
    symlink(outside.path(), dir.join(".claude")).unwrap();
    let before = files(&dir);
    let (code, out) = run(&dir, INSTALL);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("outside the repository"), "{out}");
    assert!(files(&dir) == before && files(&outside).is_empty(), "{out}");
}

// ------------------------------------------------------------------- hooks

const HOOKS_IN: &[&str] = &["hooks", "install"];
const HOOKS_OUT: &[&str] = &["hooks", "uninstall"];

fn hooks_path(dir: &Path, to: &str) {
    common::git(dir, &["config", "core.hooksPath", to]);
}

#[test]
fn hooks_install_and_uninstall_judge_both_hooks_before_they_change_one() {
    for gate in ["hooks", "hooks/pre-commit", "hooks/pre-push"] {
        let dir = repo("", &[gate]);
        hooks_path(&dir, "hooks");
        only_a_decider_passes(&dir, &format!("install {gate}"), HOOKS_IN);
        only_a_decider_passes(&dir, &format!("uninstall {gate}"), HOOKS_OUT);
        assert!(!dir.join("hooks/pre-push").exists());
    }
    let dir = repo("", &["elsewhere"]);
    hooks_path(&dir, "hooks");
    for (args, there) in [(HOOKS_IN, true), (HOOKS_OUT, false)] {
        let (code, out) = run(&dir, args);
        assert_eq!(code, 0, "{out}");
        assert_eq!(dir.join("hooks/pre-push").exists(), there);
    }
}

#[test]
fn a_refused_install_does_not_point_the_clone_at_its_hooks() {
    let dir = repo("hooks:\n  path: hooks\n", &["hooks"]);
    std::fs::create_dir(dir.join("hooks")).unwrap();
    std::fs::write(dir.join("hooks/README"), "x\n").unwrap();
    only_a_decider_passes(&dir, "point", HOOKS_IN);
    assert!(std::fs::read_to_string(dir.join(".git/config"))
        .unwrap()
        .contains("hooksPath"));
}

#[test]
fn the_hooks_folder_of_the_git_directory_is_written_and_no_gate_covers_it() {
    let dir = repo("", &["hooks", ".git", "\"**/pre-commit\""]);
    for (args, there) in [(HOOKS_IN, true), (HOOKS_OUT, false)] {
        let (code, out) = run(&dir, args);
        assert_eq!(code, 0, "{out}");
        assert_eq!(dir.join(".git/hooks/pre-push").exists(), there);
    }
    // A gated name that leads there is still the name the repository gates.
    for (gate, want) in [("linked", 2), ("elsewhere", 0)] {
        let dir = repo("", &[gate]);
        std::fs::create_dir_all(dir.join(".git/hooks")).unwrap();
        symlink(".git/hooks", dir.join("linked")).unwrap();
        hooks_path(&dir, "linked");
        let (code, out) = run(&dir, HOOKS_IN);
        assert_eq!(code, want, "{gate}: {out}");
        assert_eq!(dir.join(".git/hooks/pre-commit").exists(), want == 0);
    }
}

#[test]
fn the_pre_commit_frameworks_file_is_judged() {
    let framework = ".pre-commit-config.yaml";
    let write: &[&str] = &["hooks", "install", "--write-config"];
    let dir = repo("", &[framework]);
    std::fs::write(dir.join(framework), "repos:\n").unwrap();
    only_a_decider_passes(&dir, "framework", write);
    only_a_decider_passes(&dir, "framework uninstall", HOOKS_OUT);

    let dir = repo("", &["elsewhere"]);
    std::fs::write(dir.join(framework), "repos:\n").unwrap();
    let (code, out) = run(&dir, write);
    assert_eq!(code, 0, "{out}");
}
