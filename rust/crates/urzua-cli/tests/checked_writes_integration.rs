//! A command judges the path gate on the file it writes: the path as named and
//! the file its links lead to, never one outside the repository. Every command
//! that writes a repository file is run over the same layouts, and a source scan
//! fails on a writer that does not go through `checked_write`.
//!
//! Verifies: SPEC-8
#![cfg(unix)]

mod common;

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const ONE: &str = "docs/adr/ADR-1-a.md";
const TWO: &str = "docs/adr/ADR-2-b.md";
const INDEX: &str = "docs/INDEX.md";
const CONFIG: &str = ".urzua/config.yaml";
const ZERO: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// `identity.record-symlink-escapes` is off, so a linked record is read and its
/// writer is reached.
const SETTINGS: &str = "schema_version: 2
rules:
  identity.record-symlink-escapes: off
  header.required-fields: error
  embodiment.consistency: error
  embodiment.claim-expired:
    level: warn
    anchor_field: Last-audited
    periods: [{type: adr, status: [Accepted], days: 30}]
  index.freshness:
    level: error
    indexes: [{path: docs/INDEX.md, type: adr, format: \"- [{title}]({file})\", begin: \"<!-- b -->\", end: \"<!-- e -->\"}]
record_types:
  adr:
    dir: docs/adr
    prefix: ADR
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Embodiment, Realized-by, Last-audited, Stable-Id, Swap, Owner]
    relation_fields: {supersession: Swap}
    statuses: {values: [Proposed, Accepted, Superseded], success: [Accepted], failure: [Superseded], initial: [Proposed], transitions: {Proposed: [Accepted], Accepted: [Superseded]}, superseded: Superseded}
  waiver:
    dir: docs/waiver
    prefix: WAIVER
    role: suppression
    header_shape: yaml-frontmatter
    required_fields: [Rule, Scope, Reason]
    known_fields: [Expires, Variant, Key-path, Stable-Id]
    effective_requires: [Reason, Expires]
";

fn record(n: u32, id: bool, fields: &str) -> String {
    let id = if id {
        format!("Stable-Id: 01AAAAAAAAAAAAAAAAAAAAAA{n:02}\n")
    } else {
        String::new()
    };
    format!("---\n{id}{fields}---\n# ADR-{n}: T{n}\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Filed. | **structural** |\n")
}

fn repo(one: &str, gate: &[&str]) -> common::TempDir {
    let dir = common::TempDir::new("urzua-checked-writes");
    for d in ["docs/adr", "docs/waiver", ".urzua", "shared", "src"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
        std::fs::write(dir.join(d).join(".gitkeep"), "").unwrap();
    }
    std::fs::write(dir.join(CONFIG), SETTINGS).unwrap();
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(dir.join(ONE), one).unwrap();
    let two = "Status: Accepted\nEmbodiment: Not started\n";
    std::fs::write(dir.join(TWO), record(2, true, two)).unwrap();
    std::fs::write(dir.join(INDEX), "# I\n<!-- b -->\n<!-- e -->\n").unwrap();
    if !gate.is_empty() {
        common::gate_paths(&dir, gate);
    }
    dir
}

fn commit(dir: &Path) {
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "t@example.com"],
        &["config", "user.name", "t"],
        &["add", "-A"],
        &["commit", "-q", "-m", "fixture"],
    ] {
        common::git(dir, args);
    }
}

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (out.status.code().unwrap(), text)
}

/// Moves `path` into `to` and links it back from where it was.
fn move_and_link(dir: &Path, path: &str, to: &Path) -> PathBuf {
    let real = to.join(Path::new(path).file_name().unwrap());
    link_to(dir, path, &real);
    real
}

fn link_to(dir: &Path, path: &str, real: &Path) {
    std::fs::rename(dir.join(path), real).unwrap();
    symlink(real, dir.join(path)).unwrap();
}

/// Every file under `dir` outside `.git` and the cache, with its text.
fn files(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(d) = pending.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let entry = entry.unwrap();
            let (path, kind) = (entry.path(), entry.file_type().unwrap());
            if kind.is_dir() && ![".git", "cache"].iter().any(|n| path.ends_with(n)) {
                pending.push(path);
            } else if kind.is_file() {
                out.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    out
}

struct Case {
    name: &'static str,
    args: &'static [&'static str],
    /// The text of `ADR-1`, which each of these commands rewrites.
    one: String,
}

/// The commands that rewrite a record.
fn record_commands() -> Vec<Case> {
    let unpinned = "Status: Accepted\nEmbodiment: Not started\nRealized-by: code:src/a.rs\n";
    let pinned = unpinned.replace("src/a.rs", &format!("src/a.rs@sha256:{ZERO}"));
    let case = |name, args, one| Case { name, args, one };
    let writes = [
        "--by",
        "t",
        "--actor",
        "agent",
        "--reason",
        "the code was read",
    ];
    let with = |head: &[&'static str], why: bool| -> &'static [&'static str] {
        let tail = if why { &writes[..] } else { &writes[..4] };
        Vec::leak([head, tail].concat())
    };
    vec![
        case(
            "fix",
            with(&["fix", "--apply", "--ids", ONE], false),
            record(1, true, unpinned),
        ),
        case(
            "fix --pin",
            with(&["fix", "--pin", "--apply", "--ids", ONE], true),
            record(1, true, unpinned),
        ),
        case(
            "fix --rebaseline",
            with(&["fix", "--rebaseline", "--apply", "--ids", ONE], true),
            record(1, true, &pinned),
        ),
        case(
            "reverify",
            with(&["reverify", "--apply", "--ids", ONE], true),
            record(
                1,
                true,
                "Status: Accepted\nRealized-by: code:src/a.rs\nLast-audited: 2026-01-01\n",
            ),
        ),
        case(
            "supersede",
            with(&["supersede", "ADR-1", "--with", "ADR-2", "--apply"], true),
            record(1, true, "Status: Accepted\n"),
        ),
        case(
            "migrate ids",
            &["migrate", "ids", "--apply"],
            record(1, false, "Status: Accepted\n"),
        ),
    ]
}

#[test]
fn a_command_that_rewrites_a_record_judges_the_file_the_record_links_to() {
    for c in record_commands() {
        let dir = repo(&c.one, &["shared"]);
        let real = move_and_link(&dir, ONE, &dir.join("shared"));
        commit(&dir);
        let before = files(&dir);
        let (code, out) = run(&dir, c.args);
        assert_ne!(code, 0, "{}: {out}", c.name);
        assert!(out.contains("path gate"), "{}: {out}", c.name);
        assert_eq!(files(&dir), before, "{}", c.name);
        assert!(real.is_file());

        let dir = repo(&c.one, &["elsewhere"]);
        let real = move_and_link(&dir, ONE, &dir.join("shared"));
        commit(&dir);
        let (code, out) = run(&dir, c.args);
        assert_eq!(code, 0, "{}: {out}", c.name);
        assert_ne!(std::fs::read_to_string(&real).unwrap(), c.one, "{}", c.name);
        assert!(dir.join(ONE).is_symlink(), "{}", c.name);
    }
}

#[test]
fn a_command_that_rewrites_a_record_never_writes_one_outside_the_repository() {
    for c in record_commands() {
        let dir = repo(&c.one, &[]);
        let outside = common::TempDir::new("urzua-checked-writes-out");
        let real = move_and_link(&dir, ONE, &outside);
        commit(&dir);
        let before = files(&dir);
        let (code, out) = run(&dir, c.args);
        assert_ne!(code, 0, "{}: {out}", c.name);
        assert_eq!(files(&dir), before, "{}", c.name);
        assert_eq!(std::fs::read_to_string(&real).unwrap(), c.one, "{}", c.name);
    }
}

#[test]
fn a_command_that_rewrites_a_record_leaves_its_hard_linked_twin_as_it_was() {
    for c in record_commands() {
        let dir = repo(&c.one, &["shared"]);
        let twin = dir.join("shared/twin.md");
        std::fs::hard_link(dir.join(ONE), &twin).unwrap();
        commit(&dir);
        let (code, out) = run(&dir, c.args);
        assert_eq!(code, 0, "{}: {out}", c.name);
        let text = |p: &Path| std::fs::read_to_string(p).unwrap();
        assert_eq!(text(&twin), c.one, "{}", c.name);
        assert_ne!(text(&dir.join(ONE)), c.one, "{}", c.name);
    }
}

/// `ADR-2` cites a file off the convention; the rename rewrites it.
#[test]
fn migrate_filenames_judges_each_file_it_rewrites_or_renames() {
    for (gate, link, code) in [
        ("shared", TWO, 1),
        ("shared", "docs/adr/0003-c.md", 1),
        ("elsewhere", TWO, 0),
    ] {
        let dir = repo(&record(1, true, "Status: Accepted\n"), &[gate]);
        let cites = record(2, true, "Status: Accepted\n") + "\nsee docs/adr/0003-c.md\n";
        std::fs::write(dir.join(TWO), &cites).unwrap();
        let third = record(3, true, "Status: Accepted\n");
        std::fs::write(dir.join("docs/adr/0003-c.md"), third).unwrap();
        // Not a markdown name, so that only the link leads the command to it.
        link_to(&dir, link, &dir.join("shared/behind.txt"));
        commit(&dir);
        let before = files(&dir);
        let (got, out) = run(&dir, &["migrate", "filenames", "--apply"]);
        assert_eq!(got, code, "{link}: {out}");
        assert_eq!(files(&dir) == before, code == 1, "{link}: {out}");
    }
}

/// The ways a command's file can be reached through a link into `shared`.
const LINKED: &[(&str, &str)] = &[
    ("index", INDEX),
    ("index", "docs"),
    ("new", "docs/adr"),
    ("new", "docs"),
    ("waive", "docs/waiver"),
    ("waive", "docs"),
];

fn args_of(command: &str) -> &'static [&'static str] {
    match command {
        "index" => &["index", "--apply"],
        "new" => &["new", "adr", "A thing"],
        _ => &["waive", "--from-report", "--apply", "--by", "t"],
    }
}

/// `ADR-1` lacks its required `Owner`, so there is a finding to waive.
fn linked_repo(link: &str, gate: &[&str], to: impl Fn(&Path) -> PathBuf) -> common::TempDir {
    let dir = repo(&record(1, true, "Status: Accepted\n"), gate);
    let text = std::fs::read_to_string(dir.join(CONFIG)).unwrap();
    let asks = text.replacen(
        "required_fields: [Status]",
        "required_fields: [Status, Owner]",
        1,
    );
    std::fs::write(dir.join(CONFIG), asks.replace("Swap, Owner]", "Swap]")).unwrap();
    // git lists nothing behind a linked folder, so a record stays outside it.
    std::fs::create_dir_all(dir.join("more")).unwrap();
    let text = std::fs::read_to_string(dir.join(CONFIG)).unwrap();
    let more = text.replacen(
        "dir: docs/adr\n",
        "dir: docs/adr\n    extra_dirs: [more]\n",
        1,
    );
    std::fs::write(dir.join(CONFIG), more).unwrap();
    std::fs::write(
        dir.join("more/ADR-7-m.md"),
        record(7, true, "Status: Accepted\n"),
    )
    .unwrap();
    move_and_link(&dir, link, &to(&dir));
    commit(&dir);
    dir
}

#[test]
fn a_command_that_makes_or_regenerates_a_file_judges_where_its_links_lead() {
    for (command, link) in LINKED {
        let dir = linked_repo(link, &["shared"], |d| d.join("shared"));
        let before = files(&dir);
        let (code, out) = run(&dir, args_of(command));
        assert_ne!(code, 0, "{command}, {link}: {out}");
        assert!(out.contains("path gate"), "{command}, {link}: {out}");
        assert!(
            out.contains("leads to that file"),
            "{command}, {link}: {out}"
        );
        assert_eq!(files(&dir), before, "{command}, {link}");

        let dir = linked_repo(link, &["elsewhere"], |d| d.join("shared"));
        let before = files(&dir);
        let (code, out) = run(&dir, args_of(command));
        assert_eq!(code, 0, "{command}, {link}: {out}");
        let after = files(&dir);
        assert_ne!(after, before, "{command}, {link}");
        let changed = after.iter().filter(|(p, t)| before.get(*p) != Some(t));
        for (path, _) in changed {
            assert!(path.starts_with(dir.join("shared")), "{command}: {path:?}");
        }
    }
}

#[test]
fn a_command_that_makes_or_regenerates_a_file_never_writes_outside_the_repository() {
    for (command, link) in LINKED {
        let outside = common::TempDir::new("urzua-checked-writes-out");
        let dir = linked_repo(link, &[], |_| outside.to_path_buf());
        let before = (files(&dir), files(&outside));
        let (code, out) = run(&dir, args_of(command));
        assert_ne!(code, 0, "{command}, {link}: {out}");
        assert_eq!((files(&dir), files(&outside)), before, "{command}, {link}");
    }
}

fn old_config(gate: &str) -> String {
    format!("schema_version: 1\nrecord_types:\n  adr:\n    dir: docs/adr\n    header_shape: yaml-frontmatter\n    required_fields: [Status]\nauthority:\n  deciders:\n    leads: {{logins: [lead]}}\n  gates:\n    - {{paths: [{gate}], by: leads}}\n")
}

fn old_repo(gate: &str, linked_to: Option<&Path>) -> (common::TempDir, PathBuf) {
    let dir = repo(&record(1, true, "Status: Accepted\n"), &[]);
    std::fs::write(dir.join(CONFIG), old_config(gate)).unwrap();
    let real = match linked_to {
        Some(to) => move_and_link(&dir, CONFIG, &dir.join(to)),
        None => dir.join(CONFIG),
    };
    commit(&dir);
    (dir, real)
}

#[test]
fn migrate_config_judges_the_gate_its_configuration_declares() {
    let shared = Path::new("shared");
    for (gate, linked_to) in [
        (CONFIG, None),
        ("shared", Some(shared)),
        (CONFIG, Some(shared)),
    ] {
        let (dir, real) = old_repo(gate, linked_to);
        let as_who = |login: &str, actor: Option<&str>| {
            let gh = common::gh_login_dir(login);
            let mut command = common::urzua_as(&gh);
            command.args(["migrate", "config"]).current_dir(&dir);
            if let Some(actor) = actor {
                command.args(["--actor", actor]);
            }
            let out = command.output().unwrap();
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            (out.status.code().unwrap(), text)
        };
        for (login, actor) in [
            ("lead", None),
            ("lead", Some("agent")),
            ("other", Some("human")),
        ] {
            let (code, out) = as_who(login, actor);
            assert_eq!(code, 2, "{gate} {login} {actor:?}: {out}");
            assert!(out.contains("path gate"), "{out}");
            assert!(out.contains("--actor human"), "{out}");
            assert_eq!(std::fs::read_to_string(&real).unwrap(), old_config(gate));
        }
        let (code, out) = as_who("lead", Some("human"));
        assert_eq!(code, 0, "{out}");
        assert!(std::fs::read_to_string(&real)
            .unwrap()
            .contains("schema_version: 2"));
    }
}

#[test]
fn migrate_config_writes_through_a_link_only_inside_the_repository() {
    let outside = common::TempDir::new("urzua-checked-writes-out");
    let (dir, real) = old_repo("elsewhere", Some(&outside));
    for args in [
        &["migrate", "config"][..],
        &["--config", CONFIG, "migrate", "config"],
    ] {
        let (code, out) = run(&dir, args);
        assert_eq!(code, 2, "{out}");
        assert!(out.contains("outside the repository"), "{out}");
        assert_eq!(
            std::fs::read_to_string(&real).unwrap(),
            old_config("elsewhere")
        );
    }

    let (dir, real) = old_repo("elsewhere", Some(Path::new("shared")));
    let (code, out) = run(&dir, &["migrate", "config"]);
    assert_eq!(code, 0, "{out}");
    assert!(std::fs::read_to_string(real)
        .unwrap()
        .contains("schema_version: 2"));
    assert!(dir.join(CONFIG).is_symlink());

    // The caller's own file, which no link of the repository leads to.
    let own = outside.join("own.yaml");
    std::fs::write(&own, old_config("elsewhere")).unwrap();
    let (code, out) = run(
        &dir,
        &["--config", own.to_str().unwrap(), "migrate", "config"],
    );
    assert_eq!(code, 0, "{out}");
    assert!(std::fs::read_to_string(own)
        .unwrap()
        .contains("schema_version: 2"));
}

#[test]
fn init_writes_a_named_configuration_through_a_link_only_inside_the_repository() {
    for inside in [true, false] {
        let outside = common::TempDir::new("urzua-checked-writes-out");
        let dir = common::TempDir::new("urzua-checked-writes-init");
        std::fs::create_dir_all(dir.join("shared")).unwrap();
        let to = if inside {
            dir.join("shared")
        } else {
            outside.to_path_buf()
        };
        symlink(&to, dir.join("conf")).unwrap();
        common::git(&dir, &["init", "-q"]);
        let (code, out) = run(&dir, &["--config", "conf/c.yaml", "init", "--types", "adr"]);
        assert_eq!(code, if inside { 0 } else { 2 }, "{out}");
        assert_eq!(to.join("c.yaml").exists(), inside, "{out}");
    }
}

const LOOSE: &str = "loose.yaml";

/// Gives the fixture a second configuration that declares no gate, and puts
/// `gate` into its default one.
fn with_a_loose_configuration(dir: &Path, gate: &[&str]) {
    std::fs::copy(dir.join(CONFIG), dir.join(LOOSE)).unwrap();
    if !gate.is_empty() {
        common::gate_paths(dir, gate);
    }
}

fn loose(args: &[&'static str]) -> Vec<&'static str> {
    [&["--config", LOOSE], args].concat()
}

/// [`record_commands`], and the commands that make or regenerate a file.
fn all_commands() -> Vec<Case> {
    let made = ["index", "new", "waive"].map(|name| Case {
        name,
        args: args_of(name),
        one: record(1, true, "Status: Accepted\n"),
    });
    record_commands().into_iter().chain(made).collect()
}

fn two_configurations(c: &Case, gate: &[&str]) -> common::TempDir {
    let dir = repo(&c.one, &[]);
    if c.name == "waive" {
        let text = std::fs::read_to_string(dir.join(CONFIG)).unwrap();
        let asks = text
            .replacen("fields: [Status]", "fields: [Status, Owner]", 1)
            .replace("Swap, Owner]", "Swap]");
        std::fs::write(dir.join(CONFIG), asks).unwrap();
    }
    with_a_loose_configuration(&dir, gate);
    dir
}

#[test]
fn a_command_under_another_configuration_meets_the_gates_of_the_default_one() {
    for c in all_commands() {
        let dir = two_configurations(&c, &["docs"]);
        commit(&dir);
        let before = files(&dir);
        let (code, out) = run(&dir, &loose(c.args));
        assert_ne!(code, 0, "{}: {out}", c.name);
        assert!(out.contains("path gate"), "{}: {out}", c.name);
        assert!(out.contains(CONFIG), "{}: {out}", c.name);
        assert_eq!(files(&dir), before, "{}", c.name);

        for default in ["gates elsewhere", "no gates", "none"] {
            let gate: &[&str] = match default {
                "gates elsewhere" => &["elsewhere"],
                _ => &[],
            };
            let dir = two_configurations(&c, gate);
            if default == "none" {
                std::fs::remove_file(dir.join(CONFIG)).unwrap();
            }
            commit(&dir);
            let before = files(&dir);
            let (code, out) = run(&dir, &loose(c.args));
            assert_eq!(code, 0, "{}, {default}: {out}", c.name);
            assert_ne!(files(&dir), before, "{}, {default}", c.name);
        }
    }
}

#[test]
fn a_default_configuration_of_the_older_version_has_its_gates_read() {
    for (gate, want) in [("docs", false), ("elsewhere", true)] {
        let dir = repo(&record(1, true, "Status: Accepted\n"), &[]);
        with_a_loose_configuration(&dir, &[]);
        std::fs::write(dir.join(CONFIG), old_config(gate)).unwrap();
        commit(&dir);
        let (code, out) = run(&dir, &loose(&["index", "--apply"]));
        assert_eq!(code == 0, want, "{gate}: {out}");
        assert_eq!(out.contains("path gate"), !want, "{gate}: {out}");
    }
}

#[test]
fn a_default_configuration_that_does_not_load_refuses_a_write_under_another_one() {
    for broken in [
        "schema_version: 2\nrecord_types: [\n",
        "schema_version: 99\n",
    ] {
        let outside = common::TempDir::new("urzua-checked-writes-out");
        let dir = repo(&record(1, true, "Status: Accepted\n"), &[]);
        with_a_loose_configuration(&dir, &[]);
        std::fs::write(dir.join(CONFIG), broken).unwrap();
        std::fs::write(dir.join("own.yaml"), old_config("elsewhere")).unwrap();
        let own = outside.join("own.yaml");
        std::fs::write(&own, old_config("elsewhere")).unwrap();
        commit(&dir);
        let before = files(&dir);
        for args in [
            &["--config", LOOSE, "index", "--apply"][..],
            &["--config", "own.yaml", "migrate", "config"],
            &["--config", "other.yaml", "init", "--types", "rfc"],
        ] {
            let (code, out) = run(&dir, args);
            assert_ne!(code, 0, "{args:?}: {out}");
            assert!(out.contains("does not load"), "{args:?}: {out}");
            assert!(out.contains(CONFIG), "{args:?}: {out}");
            assert_eq!(files(&dir), before, "{args:?}");
        }
        // A file that is no part of the repository is under none of its gates.
        let args = ["--config", own.to_str().unwrap(), "migrate", "config"];
        let (code, out) = run(&dir, &args);
        assert_eq!(code, 0, "{out}");
    }
}

/// Only its own file says what an older default configuration is upgraded to.
#[test]
fn migrate_config_still_upgrades_a_default_configuration() {
    for (linked_to, named) in [(None, false), (Some(Path::new("shared")), true)] {
        let (dir, real) = old_repo("elsewhere", linked_to);
        let args: &[&str] = match named {
            true => &["--config", CONFIG, "migrate", "config"],
            false => &["migrate", "config"],
        };
        let (code, out) = run(&dir, args);
        assert_eq!(code, 0, "{out}");
        let text = std::fs::read_to_string(real).unwrap();
        assert!(text.contains("schema_version: 2"), "{text}");
    }
}

#[test]
fn a_write_passes_both_configurations_gates_or_is_refused() {
    let unpinned = "Status: Accepted\nEmbodiment: Not started\nRealized-by: code:src/a.rs\n";
    for (who, actor, second_gate, want) in [
        ("lead", "human", None, 0),
        ("lead", "agent", None, 1),
        ("other", "human", None, 1),
        ("lead", "human", Some("other"), 1),
        ("lead", "human", Some("lead"), 0),
    ] {
        let dir = repo(&record(1, true, unpinned), &[]);
        with_a_loose_configuration(&dir, &["docs"]);
        if let Some(login) = second_gate {
            let gated = std::fs::read_to_string(dir.join(CONFIG)).unwrap();
            let theirs = gated.replace("logins: [lead]", &format!("logins: [{login}]"));
            std::fs::write(dir.join(LOOSE), theirs).unwrap();
        }
        commit(&dir);
        let gh = common::gh_login_dir(who);
        let out = common::urzua_as(&gh)
            .args(loose(&["fix", "--apply", "--ids", ONE, "--actor", actor]))
            .current_dir(&dir)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let case = format!("{who} {actor} {second_gate:?}: {text}");
        assert_eq!(out.status.code().unwrap(), want, "{case}");
        assert_eq!(text.contains("path gate"), want == 1, "{case}");
    }
}

#[test]
fn a_gated_status_is_gated_under_another_configuration_too() {
    for (actor, want) in [("agent", false), ("human", true)] {
        let dir = repo(&record(1, true, "Status: Accepted\n"), &[]);
        with_a_loose_configuration(&dir, &["elsewhere"]);
        let text = std::fs::read_to_string(dir.join(CONFIG)).unwrap();
        let gate = "  gates:\n    - {type: adr, to: [Superseded], by: leads}\n";
        std::fs::write(dir.join(CONFIG), text.replace("  gates:\n", gate)).unwrap();
        commit(&dir);
        let before = files(&dir);
        let gh = common::gh_login_dir("lead");
        let args = ["supersede", "ADR-1", "--with", "ADR-2", "--apply"];
        let out = common::urzua_as(&gh)
            .args(loose(&args))
            .args(["--actor", actor, "--reason", "the decision was replaced"])
            .current_dir(&dir)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.success(), want, "{actor}: {text}");
        assert_eq!(text.contains("status gate"), !want, "{actor}: {text}");
        assert_eq!(files(&dir) == before, !want, "{actor}: {text}");
    }
}

#[test]
fn migrate_config_on_a_named_file_meets_the_default_configurations_gates() {
    for (gate, who, want) in [
        ("own.yaml", "other", 2),
        ("own.yaml", "lead", 0),
        ("elsewhere", "other", 0),
    ] {
        let dir = repo(&record(1, true, "Status: Accepted\n"), &[gate]);
        let own = dir.join("own.yaml");
        std::fs::write(&own, old_config("elsewhere")).unwrap();
        commit(&dir);
        let gh = common::gh_login_dir(who);
        let out = common::urzua_as(&gh)
            .args(["--config", "own.yaml", "migrate", "config"])
            .args(["--actor", "human"])
            .current_dir(&dir)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code().unwrap(), want, "{gate} {who}: {text}");
        let migrated = std::fs::read_to_string(&own).unwrap();
        assert_eq!(migrated.contains("schema_version: 2"), want == 0);
    }
}

#[test]
fn init_under_another_configuration_writes_all_it_makes_or_nothing() {
    for (gate, want) in [("CODEOWNERS", 2), ("docs/rfc", 2), ("elsewhere", 0)] {
        let dir = repo(&record(1, true, "Status: Accepted\n"), &[gate]);
        commit(&dir);
        let before = files(&dir);
        let args = ["--config", "CODEOWNERS", "init", "--types", "rfc"];
        let (code, out) = run(&dir, &args);
        assert_eq!(code, want, "{gate}: {out}");
        assert_eq!(out.contains("path gate"), want == 2, "{gate}: {out}");
        assert_eq!(files(&dir) == before, want == 2, "{gate}: {out}");
        assert_eq!(dir.join("docs/rfc").exists(), want == 0, "{gate}");
    }
}

/// Puts a status gate into the default configuration, beside a path gate that
/// covers nothing the test writes.
fn gate_status(dir: &Path, to: &str) {
    common::gate_paths(dir, &["elsewhere"]);
    let gate = format!("  gates:\n    - {{type: adr, to: [{to}], by: leads}}\n");
    let text = std::fs::read_to_string(dir.join(CONFIG)).unwrap();
    std::fs::write(dir.join(CONFIG), text.replace("  gates:\n", &gate)).unwrap();
}

/// Runs `args` as `lead`, once as an agent and once as a person, where a status
/// gate of the default configuration names `to`.
fn only_a_decider_passes(one: &str, to: &str, prepare: &dyn Fn(&Path), args: &[&str]) {
    for (actor, want) in [("agent", false), ("human", true)] {
        let dir = repo(one, &[]);
        std::fs::copy(dir.join(CONFIG), dir.join(LOOSE)).unwrap();
        gate_status(&dir, to);
        prepare(&dir);
        commit(&dir);
        let before = files(&dir);
        let gh = common::gh_login_dir("lead");
        let out = common::urzua_as(&gh)
            .args(["--config", LOOSE])
            .args(args)
            .args(["--actor", actor])
            .current_dir(&dir)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.success(), want, "{actor}: {text}");
        assert_eq!(text.contains("status gate"), !want, "{actor}: {text}");
        assert_eq!(files(&dir) == before, !want, "{actor}: {text}");
    }
}

fn edit_loose(dir: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(dir.join(LOOSE)).unwrap();
    assert!(text.contains(from), "{text}");
    std::fs::write(dir.join(LOOSE), text.replacen(from, to, 1)).unwrap();
}

#[test]
fn a_status_is_judged_by_the_type_that_governs_the_linked_file() {
    let aliases = |dir: &Path| {
        std::fs::create_dir(dir.join("alias")).unwrap();
        for path in [ONE, TWO] {
            let name = Path::new(path).file_name().unwrap();
            symlink(Path::new("..").join(path), dir.join("alias").join(name)).unwrap();
        }
        edit_loose(dir, "dir: docs/adr\n", "dir: alias\n");
    };
    let why = ["--reason", "the decision was replaced"];
    let args = ["supersede", "ADR-1", "--with", "ADR-2", "--apply"];
    only_a_decider_passes(
        &record(1, true, "Status: Accepted\n"),
        "Superseded",
        &aliases,
        &[&args[..], &why].concat(),
    );
}

#[test]
fn a_status_is_read_from_the_field_the_default_configuration_names() {
    let renamed = |dir: &Path| {
        let fields = "relation_fields: {embodiment_state: Status, status: Owner, ";
        edit_loose(dir, "relation_fields: {", fields);
        edit_loose(
            dir,
            "record_types:\n",
            "embodiment:\n  drift: Drifted\n  tiers:\n    - {state: Accepted, evidence: code, claims_built: true}\n  none: Proposed\nrecord_types:\n",
        );
    };
    let pin = common_sha("fn a() {}\n");
    let fields = format!("Status: Proposed\nRealized-by: code:src/a.rs@sha256:{pin}\n");
    let args = ["fix", "--apply", "--ids", ONE];
    only_a_decider_passes(&record(1, true, &fields), "Accepted", &renamed, &args);
}

fn common_sha(text: &str) -> String {
    let dir = common::TempDir::new("urzua-checked-writes-sha");
    std::fs::write(dir.join("f"), text).unwrap();
    let out = std::process::Command::new("sha256sum")
        .arg(dir.join("f"))
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()[..64].to_string()
}

#[test]
fn a_record_is_not_made_at_a_gated_status() {
    for (to, want) in [("Accepted", false), ("Superseded", true)] {
        let dir = repo(&record(1, true, "Status: Accepted\n"), &[]);
        std::fs::copy(dir.join(CONFIG), dir.join(LOOSE)).unwrap();
        gate_status(&dir, to);
        edit_loose(&dir, "initial: [Proposed]", "initial: [Accepted]");
        commit(&dir);
        let before = files(&dir);
        let (code, out) = run(&dir, &loose(&["new", "adr", "A thing"]));
        assert_eq!(code == 0, want, "{to}: {out}");
        assert_eq!(out.contains("status gate"), !want, "{to}: {out}");
        assert_eq!(files(&dir) == before, !want, "{to}: {out}");
    }
}

#[test]
fn a_command_that_keeps_a_gated_status_passes_under_either_configuration() {
    for c in record_commands() {
        if c.name == "supersede" {
            continue;
        }
        for config in [CONFIG, LOOSE] {
            let dir = repo(&c.one, &[]);
            std::fs::copy(dir.join(CONFIG), dir.join(LOOSE)).unwrap();
            gate_status(&dir, "Accepted");
            commit(&dir);
            let args = [&["--config", config], c.args].concat();
            let (code, out) = run(&dir, &args);
            assert_eq!(code, 0, "{} under {config}: {out}", c.name);
            assert_ne!(std::fs::read_to_string(dir.join(ONE)).unwrap(), c.one);
        }
    }
}

#[test]
fn a_default_configuration_git_tracks_is_not_taken_for_none_when_it_is_gone() {
    type Gone = fn(&Path);
    let deleted: Gone = |d| std::fs::remove_file(d.join(CONFIG)).unwrap();
    let staged: Gone = |d| common::git(d, &["rm", "-q", CONFIG]);
    let folder: Gone = |d| std::fs::remove_dir_all(d.join(".urzua")).unwrap();
    let only_in_the_index: Gone = |d| {
        common::git(d, &["rm", "-q", "--cached", CONFIG]);
        common::git(d, &["commit", "-q", "-m", "gone"]);
        common::git(d, &["add", CONFIG]);
        std::fs::remove_file(d.join(CONFIG)).unwrap();
    };
    let dangling: Gone = |d| {
        std::fs::remove_dir_all(d.join(".urzua")).unwrap();
        symlink("nowhere", d.join(".urzua")).unwrap();
    };
    let plain: Gone = |d| {
        std::fs::remove_dir_all(d.join(".urzua")).unwrap();
        std::fs::write(d.join(".urzua"), "").unwrap();
    };
    for (gone, how) in [
        (deleted, "git checkout"),
        (staged, "git checkout"),
        (folder, "git checkout"),
        (only_in_the_index, "git checkout"),
        (dangling, "repair or remove"),
        (plain, "repair or remove"),
    ] {
        let dir = repo(&record(1, true, "Status: Accepted\n"), &[]);
        with_a_loose_configuration(&dir, &["docs"]);
        commit(&dir);
        gone(&dir);
        let before = files(&dir);
        for args in [
            &["--config", LOOSE, "index", "--apply"][..],
            &["--config", LOOSE, "new", "adr", "A thing"],
            &["--config", "other.yaml", "init", "--types", "rfc"],
        ] {
            let (code, out) = run(&dir, args);
            assert_ne!(code, 0, "{how} {args:?}: {out}");
            assert!(out.contains(how), "{args:?}: {out}");
            assert_eq!(files(&dir), before, "{how} {args:?}");
        }
        // Once its deletion is committed the repository has none.
        if gone as usize == deleted as usize {
            common::git(&dir, &["rm", "-q", CONFIG]);
            common::git(&dir, &["commit", "-q", "-m", "gone"]);
            let (code, out) = run(&dir, &["--config", LOOSE, "index", "--apply"]);
            assert_eq!(code, 0, "{out}");
        }
    }
}

#[test]
fn init_makes_a_removed_default_configuration_again_where_its_gates_allow() {
    for (gate, want) in [
        (CONFIG, 2),
        ("docs/rfc", 2),
        (".urzua/templates", 2),
        ("elsewhere", 0),
    ] {
        let dir = repo(&record(1, true, "Status: Accepted\n"), &[gate]);
        commit(&dir);
        std::fs::remove_file(dir.join(CONFIG)).unwrap();
        let before = files(&dir);
        let (code, out) = run(&dir, &["init", "--types", "rfc"]);
        assert_eq!(code, want, "{gate}: {out}");
        assert_eq!(out.contains("path gate"), want == 2, "{gate}: {out}");
        assert_eq!(files(&dir) == before, want == 2, "{gate}: {out}");
    }
}

/// `fix --conflicts` takes a status one side already decided.
#[test]
fn only_fix_conflicts_writes_without_asking_the_status_gates() {
    let users: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| common::source::production_code(text).contains("replace_resolved("))
        .map(|(path, _)| path)
        .collect();
    let want = ["checked_write.rs", "commands/fix_conflicts.rs"];
    assert_eq!(users.len(), want.len(), "{users:?}");
    for file in want {
        assert!(
            users.contains(&format!("urzua-cli/src/{file}")),
            "{users:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// The source scan: a command writes a repository file only through `checked_write`.
// ---------------------------------------------------------------------------

/// What writes, makes or renames a file, or judges a path without writing it.
const RAW: &[&str] = &[
    "fs::write",
    "fs::rename",
    "fs::copy",
    "fs::hard_link",
    "std::fs::{",
    "std::fs::*",
    "fs as ",
    "fs::symlink(",
    "fs::symlink;",
    "File::create",
    "File::options",
    "OpenOptions",
    "write_atomic",
    "write_own",
    "path_gate_refusal",
];

/// The files of `urzua-cli` and `urzua-core` that may use one, and why.
const ALLOWED: &[(&str, &str)] = &[
    ("urzua-cli/src/checked_write.rs", "the check itself"),
    ("urzua-core/src/authority.rs", "defines the gate's refusal"),
    (
        "urzua-core/src/supersede.rs",
        "judges a plan on its named paths; the command judges the files",
    ),
    ("urzua-cli/src/scope_cache.rs", "the engine's own cache"),
    (
        "urzua-cli/src/commands/new_refs.rs",
        "the numbering lock, under the git directory",
    ),
    (
        "urzua-cli/src/commands/merge_pins.rs",
        "scratch files for `git merge-file`",
    ),
    (
        "urzua-cli/src/commands/hooks_verify.rs",
        "a probe's scratch directory",
    ),
    (
        "urzua-cli/src/commands/hooks.rs",
        "the hook installer, which refuses links itself",
    ),
    ("urzua-cli/src/harness/mod.rs", "the harness installer"),
    (
        "urzua-cli/src/harness/post_command.rs",
        "the harness's own state",
    ),
    (
        "urzua-cli/src/harness/record.rs",
        "the harness's own snapshots",
    ),
    ("urzua-cli/src/harness/run.rs", "the override log"),
    (
        "urzua-cli/src/harness/run/question.rs",
        "the harness's own state",
    ),
    (
        "urzua-cli/src/harness/hook/once.rs",
        "the harness's own state",
    ),
];

fn raw_writes(source: &str) -> Vec<&'static str> {
    let code = common::source::production_code(source);
    RAW.iter()
        .copied()
        .filter(|api| code.contains(api))
        .collect()
}

fn sources() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for name in ["urzua-cli", "urzua-core"] {
        for (path, text) in files(&crates.join(name).join("src")) {
            let rel = path.strip_prefix(&crates).unwrap().display().to_string();
            let is_test = rel.ends_with("/tests.rs") || rel.ends_with("_tests.rs");
            if rel.ends_with(".rs") && !is_test {
                out.push((rel, String::from_utf8(text).unwrap()));
            }
        }
    }
    out
}

#[test]
fn every_writer_goes_through_the_check_or_has_a_reason_not_to() {
    let found: Vec<(String, Vec<&str>)> = sources()
        .into_iter()
        .map(|(path, text)| (path, raw_writes(&text)))
        .filter(|(_, raw)| !raw.is_empty())
        .collect();
    for (path, raw) in &found {
        assert!(
            ALLOWED.iter().any(|(allowed, _)| allowed == path),
            "{path} uses {raw:?}: write a repository file through `checked_write::Writer`, or list the file here with the reason"
        );
    }
    for (allowed, _) in ALLOWED {
        assert!(
            found.iter().any(|(path, _)| path == allowed),
            "{allowed} writes nothing itself any more: take it off the list"
        );
    }
}

#[test]
fn the_scan_sees_each_way_to_write() {
    for planted in [
        "std::fs::write(p, t)",
        "use std::fs::{write};",
        "use std::fs as disk;",
        "urzua_io::write_atomic_at(p, t)",
        "std::fs::File::create(p)",
        "authority::path_gate_refusal(a, p, None)",
    ] {
        assert!(!raw_writes(planted).is_empty(), "missed: {planted}");
    }
    assert!(raw_writes("// fs::write\nfn ok() {}").is_empty());
}
