//! A file in another repository than the one a command runs in meets the gates of
//! every repository that holds it: one beside the current one, one nested in it,
//! and the one around it.
//!
//! Verifies: SPEC-8
#![cfg(unix)]

mod common;

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const CONFIG: &str = ".urzua/config.yaml";
const PLAIN: &str = "schema_version: 2
record_types:
  adr:
    dir: docs/adr
    prefix: ADR
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Stable-Id]
    statuses: {values: [Proposed, Accepted], success: [Accepted], initial: [Proposed], transitions: {Proposed: [Accepted]}}
";

fn old(gate: &str) -> String {
    format!("schema_version: 1\nrecord_types:\n  adr:\n    dir: docs/adr\n    header_shape: yaml-frontmatter\n    required_fields: [Status]\nauthority:\n  deciders:\n    leads: {{logins: [lead]}}\n  gates:\n    - {{paths: [{gate}], by: leads}}\n")
}

fn commit(dir: &Path) {
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "t@example.com"],
        &["config", "user.name", "t"],
        &["add", "-A"],
        &["commit", "-q", "--allow-empty", "-m", "fixture"],
    ] {
        common::git(dir, args);
    }
}

/// A committed repository at `dir` whose default configuration gates `gate`.
fn repo(dir: &Path, gate: &[&str]) {
    for d in [".urzua", "docs/adr", "gated", "open"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
        std::fs::write(dir.join(d).join(".keep"), "").unwrap();
    }
    std::fs::write(dir.join(CONFIG), PLAIN).unwrap();
    if !gate.is_empty() {
        common::gate_paths(dir, gate);
    }
    commit(dir);
}

struct Two {
    dir: common::TempDir,
    here: PathBuf,
    there: PathBuf,
}

/// The repository the commands run in, and one beside it.
fn two(gate: &[&str]) -> Two {
    let dir = common::TempDir::new("urzua-other-repositories");
    let root = dir.canonicalize().unwrap();
    let (here, there) = (root.join("here"), root.join("there"));
    repo(&here, &[]);
    repo(&there, gate);
    Two { dir, here, there }
}

fn run_with(mut command: std::process::Command, dir: &Path, args: &[&str]) -> (i32, String) {
    let out = command.args(args).current_dir(dir).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (out.status.code().unwrap(), text)
}

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    run_with(common::urzua(), dir, args)
}

/// The commands that write a file the caller names, with what they find there.
fn writers(file: &Path) -> Vec<(Vec<String>, Option<String>)> {
    let named = file.display().to_string();
    let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    vec![
        (words(&["board", "--out", &named]), None),
        (
            words(&["roadmap", "--format", "html", "--out", &named]),
            None,
        ),
        (
            words(&["--config", &named, "migrate", "config"]),
            Some(old("elsewhere")),
        ),
        (words(&["--config", &named, "init", "--types", "rfc"]), None),
    ]
}

/// Runs each writer on `named`, which is `real`, and says whether it was written.
fn each_writer(t: &Two, named: &Path, real: &Path, want: bool, says: &str) {
    for (args, before) in writers(named) {
        let _ = std::fs::remove_file(real);
        if let Some(text) = &before {
            std::fs::write(real, text).unwrap();
        } else if common_is_link(named) {
            // `init` and a page need a link that leads to a file.
            if args.contains(&"init".to_string()) {
                continue;
            }
            std::fs::write(real, "old\n").unwrap();
        }
        let old = std::fs::read(real).ok();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (code, out) = run(&t.here, &args);
        assert_eq!(code == 0, want, "{args:?}: {out}");
        assert_eq!(std::fs::read(real).ok() != old, want, "{args:?}: {out}");
        assert!(want || out.contains(says), "{args:?} lacks {says}: {out}");
        let _ = std::fs::remove_dir_all(t.here.join("docs/rfc"));
        let _ = std::fs::remove_dir_all(t.here.join(".urzua/templates"));
    }
}

fn common_is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

#[test]
fn a_named_file_in_another_repository_meets_its_path_gates() {
    let t = two(&["gated"]);
    let (gated, open) = (t.there.join("gated/f.yaml"), t.there.join("open/f.yaml"));
    let config = t.there.join(CONFIG).display().to_string();
    each_writer(&t, &gated, &gated, false, "path gate");
    each_writer(&t, &gated, &gated, false, &config);
    each_writer(&t, &open, &open, true, "");

    for gate in ["elsewhere", ""] {
        let t = two(if gate.is_empty() { &[] } else { &["elsewhere"] });
        let file = t.there.join("gated/f.yaml");
        each_writer(&t, &file, &file, true, "");
    }
}

#[test]
fn a_named_file_in_no_repository_or_one_without_a_configuration_is_the_callers_own() {
    let t = two(&["gated"]);
    let own = t.dir.canonicalize().unwrap().join("own.yaml");
    each_writer(&t, &own, &own, true, "");

    common::git(&t.there, &["rm", "-q", CONFIG]);
    common::git(&t.there, &["commit", "-q", "-m", "gone"]);
    let file = t.there.join("gated/f.yaml");
    each_writer(&t, &file, &file, true, "");

    // A folder that only has the name of a git directory.
    let root = t.dir.canonicalize().unwrap().join("odd");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    let file = root.join("f.yaml");
    each_writer(&t, &file, &file, true, "");
}

#[test]
fn a_link_into_another_repository_is_judged_where_it_leads() {
    for (gate, want) in [("gated", false), ("elsewhere", true)] {
        let t = two(&[gate]);
        let root = t.dir.canonicalize().unwrap();
        symlink(t.there.join("gated/f.yaml"), root.join("link.yaml")).unwrap();
        symlink(t.there.join("gated"), root.join("folder")).unwrap();
        let real = t.there.join("gated/f.yaml");
        each_writer(&t, &root.join("link.yaml"), &real, want, "path gate");
        each_writer(&t, &root.join("folder/f.yaml"), &real, want, "path gate");
    }
    // The name in the other repository counts too, wherever it leads.
    let t = two(&["gated"]);
    let root = t.dir.canonicalize().unwrap();
    symlink(&root, t.there.join("gated/out")).unwrap();
    let real = root.join("f.yaml");
    each_writer(
        &t,
        &t.there.join("gated/out/f.yaml"),
        &real,
        false,
        "path gate",
    );
}

#[test]
fn the_other_repositorys_configuration_must_load_and_be_there() {
    let t = two(&["elsewhere"]);
    let file = t.there.join("open/f.yaml");
    std::fs::write(t.there.join(CONFIG), "record_types: [\n").unwrap();
    each_writer(&t, &file, &file, false, "does not load");
    std::fs::remove_file(t.there.join(CONFIG)).unwrap();
    let restore = format!("git -C '{}' checkout HEAD -- {CONFIG}", t.there.display());
    each_writer(&t, &file, &file, false, &restore);

    // What a git hook hands on names the repository the hook runs in.
    let named = file.display().to_string();
    let mut in_a_hook = common::urzua();
    in_a_hook.env("GIT_DIR", t.here.join(".git"));
    let (code, out) = run_with(in_a_hook, &t.here, &["board", "--out", &named]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("checkout HEAD"), "{out}");
}

#[test]
fn a_person_in_the_group_passes_the_other_repositorys_gate() {
    for (who, actor, want) in [
        ("lead", "human", true),
        ("lead", "agent", false),
        ("other", "human", false),
    ] {
        let t = two(&["gated"]);
        let file = t.there.join("gated/f.yaml");
        std::fs::write(&file, old("elsewhere")).unwrap();
        let gh = common::gh_login_dir(who);
        let named = file.display().to_string();
        let args = ["--config", &named, "migrate", "config", "--actor", actor];
        let (code, out) = run_with(common::urzua_as(&gh), &t.here, &args);
        assert_eq!(code == 0, want, "{who} {actor}: {out}");
    }
}

#[test]
fn another_repositorys_default_configuration_is_judged_as_at_home() {
    // An upgrade is judged by the gates of the file itself.
    for (gate, want) in [(CONFIG, false), ("elsewhere", true)] {
        let t = two(&[]);
        let config = t.there.join(CONFIG);
        std::fs::write(&config, old(gate)).unwrap();
        let named = config.display().to_string();
        let (code, out) = run(&t.here, &["--config", &named, "migrate", "config"]);
        assert_eq!(code == 0, want, "{gate}: {out}");
    }
    // One that is made again is judged by the copy git keeps.
    for (gate, want) in [(CONFIG, false), ("elsewhere", true)] {
        let t = two(&[gate]);
        let config = t.there.join(CONFIG);
        std::fs::remove_file(&config).unwrap();
        let named = config.display().to_string();
        let (code, out) = run(&t.here, &["--config", &named, "init", "--types", "rfc"]);
        assert_eq!(code == 0, want, "{gate}: {out}");
        assert_eq!(config.exists(), want, "{gate}: {out}");
        assert_eq!(out.contains("path gate"), !want, "{gate}: {out}");
    }
}

/// The ways a repository can stand inside another.
fn nested(kind: &str, outer_gate: &[&str], inner_gate: &[&str]) -> (common::TempDir, PathBuf) {
    let dir = common::TempDir::new("urzua-other-repositories-nested");
    let root = dir.canonicalize().unwrap();
    let outer = root.join("outer");
    repo(&outer, outer_gate);
    let inner = outer.join("sub");
    match kind {
        "clone" => repo(&inner, inner_gate),
        "worktree" => {
            common::git(&outer, &["worktree", "add", "-q", "--detach", "sub"]);
            std::fs::write(inner.join(CONFIG), PLAIN).unwrap();
            if !inner_gate.is_empty() {
                common::gate_paths(&inner, inner_gate);
            }
        }
        _ => {
            let source = root.join("source");
            repo(&source, inner_gate);
            let allow = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
            let add = ["add", source.to_str().unwrap(), "sub"];
            common::git(&outer, &[&allow[..], &add].concat());
        }
    }
    (dir, outer)
}

#[test]
fn a_file_of_a_nested_repository_meets_the_gates_of_both() {
    for kind in ["clone", "worktree", "submodule"] {
        for (outer_gate, inner_gate, want) in [
            (&["elsewhere"][..], &["gated"][..], false),
            (&["sub/gated"], &["elsewhere"], false),
            (&["sub/gated"], &[], false),
            (&["elsewhere"], &["elsewhere"], true),
            (&[], &[], true),
            // The gate of each repository names a path of its own.
            (&["gated"], &["sub"], true),
        ] {
            let (_dir, outer) = nested(kind, outer_gate, inner_gate);
            let inner = outer.join("sub");
            for (at, file) in [(&outer, "sub/gated/p.html"), (&inner, "gated/p.html")] {
                let case = format!("{kind} {outer_gate:?} {inner_gate:?} {file}");
                let (code, out) = run(at, &["board", "--out", file]);
                assert_eq!(code == 0, want, "{case}: {out}");
                assert_eq!(out.contains("path gate"), !want, "{case}: {out}");
                let made = inner.join("gated/p.html");
                assert_eq!(made.exists(), want, "{case}");
                let _ = std::fs::remove_file(made);
            }
        }
    }
}

fn edit(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{text}");
    std::fs::write(path, text.replacen(from, to, 1)).unwrap();
}

#[test]
fn a_record_made_in_a_nested_repository_meets_its_status_gates() {
    for (to, want) in [("Proposed", false), ("Accepted", true)] {
        let (_dir, outer) = nested("clone", &[], &["elsewhere"]);
        let gate = format!("  gates:\n    - {{type: adr, to: [{to}], by: leads}}\n");
        edit(&outer.join("sub").join(CONFIG), "  gates:\n", &gate);
        edit(&outer.join(CONFIG), "dir: docs/adr", "dir: sub/docs/adr");
        let (code, out) = run(&outer, &["new", "adr", "A thing"]);
        assert_eq!(code == 0, want, "{to}: {out}");
        assert_eq!(out.contains("status gate"), !want, "{to}: {out}");
        let made = std::fs::read_dir(outer.join("sub/docs/adr"))
            .unwrap()
            .count();
        assert_eq!(made, if want { 2 } else { 1 }, "{to}");
    }
}

#[test]
fn a_worktree_kept_in_a_git_directory_is_not_a_part_of_the_repository_around_it() {
    let t = two(&["\"**/p.html\"", ".git"]);
    let tree = t.there.join(".git/tree");
    let add = ["worktree", "add", "-q", "--detach", tree.to_str().unwrap()];
    common::git(&t.there, &add);
    std::fs::write(tree.join(CONFIG), PLAIN).unwrap();
    let (code, out) = run(&tree, &["board", "--out", "p.html"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_device_and_a_pipe_stay_writable() {
    let t = two(&["gated"]);
    let (code, out) = run(&t.here, &["board", "--out", "/dev/null"]);
    assert_eq!(code, 0, "{out}");
    let script = "\"$0\" board --out /dev/stderr 2>&1 >/dev/null | grep -qi '<html'";
    let status = common::command_with_stub_gh("sh")
        .args(["-c", script, env!("CARGO_BIN_EXE_urzua")])
        .current_dir(&t.here)
        .status()
        .unwrap();
    assert!(status.success());
}

/// A `git` that notes each call.
fn counted_git(at: &Path) -> std::ffi::OsString {
    use std::os::unix::fs::PermissionsExt;
    let found = std::process::Command::new("sh")
        .args(["-c", "command -v git"])
        .output()
        .unwrap();
    let git = String::from_utf8(found.stdout).unwrap();
    let text = format!(
        "#!/bin/sh\necho x >>'{}'\nexec {} \"$@\"\n",
        at.join("calls").display(),
        git.trim()
    );
    std::fs::write(at.join("git"), text).unwrap();
    std::fs::set_permissions(at.join("git"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut paths = vec![at.to_path_buf()];
    paths.extend(std::env::split_paths(&common::path_with_stub_gh()));
    std::env::join_paths(paths).unwrap()
}

#[test]
fn the_repositories_around_a_file_are_asked_for_once_per_folder() {
    let calls = |records: usize| {
        let (dir, outer) = nested("clone", &[], &[]);
        let sub = outer.join("sub");
        common::git(&sub, &["rm", "-q", CONFIG]);
        common::git(&sub, &["commit", "-q", "-m", "none"]);
        edit(
            &outer.join(CONFIG),
            "dir: docs/adr",
            "dir: sub/docs/adr\n    extra_dirs: [docs/adr]",
        );
        symlink("../../sub/docs/adr", outer.join("docs/adr/in")).unwrap();
        for n in 1..=records {
            let name = format!("sub/docs/adr/ADR-{n}-a.md");
            std::fs::write(
                outer.join(name),
                format!("---\nStatus: Proposed\n---\n# ADR-{n} — a\n"),
            )
            .unwrap();
        }
        // git lists nothing inside the nested one, so its folder is its own here.
        std::fs::remove_dir_all(sub.join(".git")).unwrap();
        common::git(&outer, &["add", "-A"]);
        common::git(&sub, &["init", "-q"]);
        let bin = dir.join("bin");
        std::fs::create_dir(&bin).unwrap();
        let mut command = common::urzua();
        command.env("PATH", counted_git(&bin));
        let (code, out) = run_with(command, &outer, &["migrate", "ids", "--apply"]);
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains(&format!("\"written\": {records}"))
                || out.contains(&format!("\"written\":{records}")),
            "{out}"
        );
        std::fs::read_to_string(bin.join("calls"))
            .unwrap()
            .lines()
            .count()
    };
    assert_eq!(calls(2), calls(9));
}

#[test]
fn a_separate_git_directory_is_known_inside_a_git_hook_of_another_repository() {
    let t = two(&[]);
    let store = t.dir.canonicalize().unwrap().join("store");
    let at = store.display().to_string();
    common::git(&t.there, &["init", "-q", "--separate-git-dir", &at]);
    let page = store.join("p.html");
    for hook in [false, true] {
        let mut command = common::urzua();
        if hook {
            command.env("GIT_DIR", t.here.join(".git"));
        }
        let out = page.display().to_string();
        let (code, out) = run_with(command, &t.here, &["board", "--out", &out]);
        assert_eq!(code, 2, "in a hook: {hook}: {out}");
        assert!(!page.exists(), "in a hook: {hook}");
    }
}
