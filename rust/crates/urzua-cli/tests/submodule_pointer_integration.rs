//! BUG-315: a submodule's pointer is this repository's own, so a change to it is
//! a changed path whatever `.gitmodules` or the repository's git configuration
//! says about the submodule.

mod common;

use std::path::Path;
use std::process::Command;

const ADR: &str = "docs/adr/ADR-1-a.md";

fn git(dir: &Path, args: &[&str]) {
    let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let out = Command::new("git")
        .args(who)
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn config(logins: &str) -> String {
    format!("schema_version: 2\nrules: {{diff.decider-required: error}}\nrecord_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Status]\n    statuses: {{values: [Proposed, Accepted]}}\nauthority:\n  decider_table: base\n  deciders:\n    m: {{logins: [{logins}]}}\n  gates:\n    - {{type: adr, to: [Accepted], by: m}}\n    - {{paths: [shared], by: m}}\nharness:\n  guardrails:\n    protected-paths: {{enabled: true}}\n    post-command: {{enabled: true}}\n")
}

fn write(at: &Path, text: &str) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

/// A submodule at `at` whose commit holds `text` as `config.yaml`.
fn point(root: &Path, at: &str, text: &str) {
    let sub = root.join(at);
    if !sub.join(".git").exists() {
        std::fs::create_dir_all(&sub).unwrap();
        git(&sub, &["init", "-q"]);
    }
    write(&sub.join("config.yaml"), text);
    git(&sub, &["add", "-A"]);
    git(&sub, &["commit", "-q", "-m", "s"]);
}

/// The places git reads how a submodule is shown from, with none first.
const SHOWN: [&str; 4] = ["plain", "gitmodules", "submodule-config", "diff-config"];

fn show(root: &Path, at: &str, how: &str) {
    let mut modules = format!("[submodule \"{at}\"]\n\tpath = {at}\n\turl = ./{at}\n");
    match how {
        "gitmodules" => modules.push_str("\tignore = all\n"),
        "submodule-config" => {
            git(root, &["config", &format!("submodule.{at}.ignore"), "all"]);
        }
        "diff-config" => git(root, &["config", "diff.ignoreSubmodules", "all"]),
        _ => {}
    }
    write(&root.join(".gitmodules"), &modules);
}

/// Commits the change with the pointer staged by its path in the index, as a
/// checkout that shows the submodule stages it.
fn commit(root: &Path, at: &str) {
    git(root, &["add", "-A"]);
    let out = Command::new("git")
        .args(["-C", at, "rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .unwrap();
    let id = String::from_utf8(out.stdout).unwrap();
    let entry = format!("160000,{},{at}", id.trim());
    git(root, &["update-index", "--add", "--cacheinfo", &entry]);
    git(root, &["commit", "-q", "-m", "c"]);
}

fn repo(name: &str, at: &str, lay: impl FnOnce(&Path)) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-submodule-{name}"));
    git(&dir, &["init", "-q"]);
    write(&dir.join(ADR), "---\nStatus: Proposed\n---\n# ADR-1: T\n");
    point(&dir, at, &config("Alice"));
    show(&dir, at, "plain");
    lay(&dir);
    commit(&dir, at);
    git(&dir, &["tag", "base"]);
    dir
}

fn urzua(dir: &Path, args: &[&str], stdin: &str) -> (i32, serde_json::Value) {
    let mut child = common::urzua()
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    common::write_stdin(&mut child, stdin);
    let out = child.wait_with_output().unwrap();
    let v = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    (out.status.code().unwrap(), v)
}

fn check(dir: &Path) -> (i32, serde_json::Value) {
    let actors = dir.join(".git/actors.json");
    write(
        &actors,
        r#"{"schema": 1, "pr_author": "mallory", "approvers": []}"#,
    );
    let actors = actors.to_str().unwrap();
    urzua(dir, &["check", "--base", "base", "--actors", actors], "")
}

#[test]
fn a_gated_submodule_pointer_needs_its_decider_however_the_submodule_is_shown() {
    for how in SHOWN {
        for checked_out in [true, false] {
            let dir = repo(&format!("gate-{how}-{checked_out}"), "shared", |r| {
                write(&r.join(".urzua/config.yaml"), &config("Alice"))
            });
            point(&dir, "shared", "a: 1\n");
            show(&dir, "shared", how);
            commit(&dir, "shared");
            if !checked_out {
                std::fs::remove_dir_all(dir.join("shared")).unwrap();
                std::fs::create_dir(dir.join("shared")).unwrap();
            }
            let (code, v) = check(&dir);
            assert_eq!(code, 1, "{how} {checked_out}: {v}");
            let gated = v["findings"].as_array().unwrap();
            assert!(gated.iter().any(|f| f["file"] == "shared"), "{how}: {v}");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_configuration_in_a_submodule_is_the_bases_only_while_the_pointer_is() {
    for how in SHOWN {
        for (at, link) in [("shared", true), (".urzua", false)] {
            let dir = repo(&format!("config-{how}-{link}"), at, |r| {
                if link {
                    std::fs::create_dir_all(r.join(".urzua")).unwrap();
                    let to = "../shared/config.yaml";
                    std::os::unix::fs::symlink(to, r.join(".urzua/config.yaml")).unwrap();
                }
            });
            show(&dir, at, how);
            write(&dir.join(ADR), "---\nStatus: Accepted\n---\n# ADR-1: T\n");
            commit(&dir, at);
            let (code, v) = check(&dir);
            assert_eq!(code, 1, "{how} {at}, the same pointer: {v}");
            point(&dir, at, &config("Alice, mallory"));
            commit(&dir, at);
            let (code, v) = check(&dir);
            assert_eq!(code, 2, "{how} {at}: {v}");
            assert!(v["error"].as_str().unwrap().contains("submodule"), "{v}");
        }
    }
}

/// The submodule is not checked out, so only the list of what was committed can
/// name it.
#[test]
fn the_post_command_report_names_a_committed_submodule_pointer() {
    for how in SHOWN {
        let dir = repo(&format!("post-{how}"), "shared", |r| {
            write(&r.join(".gitignore"), ".urzua/cache/\n");
            write(&r.join(".urzua/config.yaml"), &config("Alice"))
        });
        std::fs::remove_dir_all(dir.join("shared")).unwrap();
        std::fs::create_dir(dir.join("shared")).unwrap();
        let request = serde_json::json!({
            "event": "post-command", "tool": "Bash", "paths": [], "actor": "agent", "cwd": dir.path()
        })
        .to_string();
        let post = ["harness", "run", "post-command"];
        urzua(&dir, &post, &request);
        show(&dir, "shared", how);
        git(&dir, &["add", ".gitmodules"]);
        let entry = format!("160000,{},shared", "2".repeat(40));
        git(&dir, &["update-index", "--cacheinfo", &entry]);
        git(&dir, &["commit", "-q", "-m", "c"]);
        let (_, v) = urzua(&dir, &post, &request);
        assert_eq!(v["verdict"], "allow-with-warnings", "{how}: {v}");
        let said = v["message"].as_str().unwrap();
        assert!(said.contains("shared"), "{how}: {v}");
    }
}

fn replaced(dir: &Path) -> Vec<String> {
    let (_, v) = urzua(dir, &["check", "--base", "base"], "");
    assert!(v.get("error").is_none(), "{v}");
    let notices = v["notices"].as_array().unwrap().iter();
    notices
        .filter(|n| n["subject"] == "record-directory-replaced")
        .map(|n| {
            assert_eq!(n["severity"], "warning", "{n}");
            n["message"].as_str().unwrap().to_string()
        })
        .collect()
}

/// Its records leave the corpus without one of them being named by a finding.
#[cfg(unix)]
#[test]
fn a_record_directory_the_change_makes_a_submodule_or_a_link_is_said() {
    let with_records = |name: &str| {
        repo(name, "shared", |r| {
            write(&r.join(".urzua/config.yaml"), &config("Alice"));
            let text = "---\nStatus: Proposed\n---\n# ADR-2: T\n";
            write(&r.join("docs/adr/ADR-2-b.md"), text);
            write(&r.join("docs/notes.txt"), "x\n");
            write(&r.join("empty/a.txt"), "x\n");
        })
    };
    let dir = with_records("replaced-submodule");
    git(&dir, &["rm", "-r", "-q", "docs/adr"]);
    point(&dir, "docs/adr", "a: 1\n");
    commit(&dir, "docs/adr");
    let said = replaced(&dir);
    assert_eq!(said.len(), 1, "{said:?}");
    let want = "docs/adr held 2 record(s) at the merge base, and the change makes it a submodule";
    assert!(said[0].starts_with(want), "{said:?}");

    for (at, moved_type) in [("docs/adr", false), ("docs", false), ("docs/adr", true)] {
        let dir = with_records("replaced-link");
        git(&dir, &["rm", "-r", "-q", at]);
        let _ = std::fs::create_dir_all(dir.join(at).parent().unwrap());
        std::os::unix::fs::symlink("elsewhere", dir.join(at)).unwrap();
        if moved_type {
            let text = config("Alice").replace("dir: docs/adr", "dir: decisions");
            write(&dir.join(".urzua/config.yaml"), &text);
            let text = "---\nStatus: Proposed\n---\n# ADR-9: T\n";
            write(&dir.join("decisions/ADR-9-c.md"), text);
        }
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "c"]);
        let said = replaced(&dir);
        assert_eq!(said.len(), 1, "{at}: {said:?}");
        let want = format!(
            "{at} held 2 record(s) at the merge base, and the change makes it a symbolic link"
        );
        assert!(said[0].starts_with(&want), "{said:?}");
    }

    let dir = with_records("replaced-other");
    git(&dir, &["rm", "-r", "-q", "empty"]);
    std::os::unix::fs::symlink("docs", dir.join("empty")).unwrap();
    point(&dir, "shared", "a: 1\n");
    commit(&dir, "shared");
    assert_eq!(replaced(&dir), [""; 0], "neither held a record");
}

/// A name git repeats in an answer, or that holds a line break, is only a name.
#[cfg(unix)]
#[test]
fn a_place_is_looked_up_whatever_its_name_holds() {
    let names = ["my tree", "my tree x", "my tree 5", "a\nb", "docs/adr tree"];
    let dir = repo("names", "shared", |r| {
        write(&r.join(".urzua/config.yaml"), &config("Alice"))
    });
    for name in names {
        std::os::unix::fs::symlink("elsewhere", dir.join(name)).unwrap();
        point(&dir, &format!("sub/{name}"), "a: 1\n");
        commit(&dir, &format!("sub/{name}"));
    }
    assert_eq!(replaced(&dir), [""; 0]);

    for name in names {
        for submodule in [false, true] {
            let dir = repo("named-dir", "shared", |r| {
                let quoted = serde_json::to_string(name).unwrap();
                let text = config("Alice").replace("dir: docs/adr", &format!("dir: {quoted}"));
                write(&r.join(".urzua/config.yaml"), &text);
                let text = "---\nStatus: Proposed\n---\n# ADR-2: T\n";
                write(&r.join(name).join("ADR-2-b.md"), text);
            });
            git(&dir, &["rm", "-r", "-q", name]);
            if submodule {
                point(&dir, name, "a: 1\n");
                commit(&dir, name);
            } else {
                std::os::unix::fs::symlink("elsewhere", dir.join(name)).unwrap();
                git(&dir, &["add", "-A"]);
                git(&dir, &["commit", "-q", "-m", "c"]);
            }
            let (_, v) = urzua(&dir, &["check", "--base", "base"], "");
            let said = v["notices"].to_string();
            let want = "held 1 record(s) at the merge base";
            assert!(said.contains(want), "{name:?} {submodule}: {v}");
        }
    }
}

/// Staged or not, and whether or not the submodule's directory is there.
#[cfg(unix)]
#[test]
fn a_replaced_directory_is_said_before_the_change_is_committed() {
    let base = |name: &str| {
        repo(name, "shared", |r| {
            write(&r.join(".urzua/config.yaml"), &config("Alice"));
            write(&r.join("elsewhere/a.txt"), "x\n");
        })
    };
    for to in ["../elsewhere", "../nothing"] {
        let dir = base("unstaged");
        std::fs::remove_dir_all(dir.join("docs/adr")).unwrap();
        std::os::unix::fs::symlink(to, dir.join("docs/adr")).unwrap();
        for staged in [false, true] {
            if staged {
                git(&dir, &["add", "-A"]);
            }
            assert_eq!(replaced(&dir).len(), 1, "{to}, staged {staged}");
        }
    }
    let dir = base("no-directory");
    git(&dir, &["rm", "-r", "-q", "docs/adr"]);
    point(&dir, "docs/adr", "a: 1\n");
    commit(&dir, "docs/adr");
    std::fs::remove_dir_all(dir.join("docs/adr")).unwrap();
    assert_eq!(replaced(&dir).len(), 1);
}
