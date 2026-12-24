//! BUG-319: a `--base` run judges what is committed. A git attribute can make the
//! checkout of a file hold other content than the commit; a run that read such a
//! file refuses and names it, and a change of the attribute is a change of the file.

mod common;

use std::path::Path;
use std::process::Command;

const ADR: &str = "docs/adr/ADR-1-a.md";
const CONFIG: &str = "schema_version: 2\nrules: {diff.decider-required: error, embodiment.pin-stale: error}\nrecord_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Status]\n    known_fields: [Realized-by]\n    statuses: {values: [Proposed, Accepted]}\nauthority:\n  decider_table: base\n  deciders:\n    m: {logins: [Alice]}\n  gates:\n    - {type: adr, to: [Accepted], by: m}\n    - {paths: [ci], by: m}\n";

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

fn write(dir: &Path, rel: &str, text: &str) {
    let at = dir.join(rel);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

fn record(status: &str) -> String {
    format!("---\nStatus: {status}\n---\n# ADR-1: T\n\n$Id$\n")
}

fn sha256(content: &str) -> String {
    use std::io::Write;
    let mut child = Command::new("sha256sum")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(content.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
}

/// Commits `files` and checks them out again, as a clone does.
fn commit(dir: &Path, files: &[(&str, &str)]) {
    for (rel, text) in files {
        write(dir, rel, text);
    }
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", "c"]);
    git(dir, &["rm", "-r", "-q", "--cached", "."]);
    git(dir, &["reset", "-q", "--hard"]);
}

fn repo(name: &str, files: &[(&str, &str)]) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-as-committed-{name}"));
    git(&dir, &["init", "-q"]);
    // A driver as a runner sets one up: what it gives on checkout is undone on add.
    git(
        &dir,
        &["config", "filter.swap.smudge", "sed s/Accepted/Proposed/"],
    );
    git(
        &dir,
        &["config", "filter.swap.clean", "sed s/Proposed/Accepted/"],
    );
    commit(&dir, files);
    git(&dir, &["tag", "start"]);
    dir
}

fn check(dir: &Path, who: &str) -> (i32, serde_json::Value) {
    let actors = dir.join(".git/actors.json");
    let text = serde_json::json!({"schema": 1, "pr_author": who, "approvers": []});
    std::fs::write(&actors, text.to_string()).unwrap();
    let out = common::urzua()
        .args(["check", "--base", "start", "--actors"])
        .arg(&actors)
        .current_dir(dir)
        .output()
        .unwrap();
    let v = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    (out.status.code().unwrap(), v)
}

fn assert_refused(dir: &Path, file: &str, attribute: &str) {
    let (code, v) = check(dir, "alice");
    assert_eq!((code, v["status"].as_str()), (2, Some("not-run")), "{v}");
    let error = v["error"].as_str().unwrap();
    assert!(error.contains(file) && error.contains(attribute), "{error}");
}

#[test]
fn a_change_that_adds_an_attribute_to_a_file_the_run_reads_is_refused() {
    let base = [(".urzua/config.yaml", CONFIG), (ADR, &record("Proposed"))];
    for (name, attributes, file, text, said) in [
        ("ident", "docs/** ident\n", ADR, record("Accepted"), "ident"),
        (
            "filter",
            "docs/** filter=swap\n",
            ADR,
            record("Accepted"),
            "filter=swap",
        ),
        (
            "config",
            ".urzua/** ident\n",
            ".urzua/config.yaml",
            format!("{CONFIG}# $Id$\n"),
            "ident",
        ),
        (
            "macro",
            "[attr]x ident\ndocs/** x\n",
            ADR,
            record("Accepted"),
            "ident",
        ),
    ] {
        let dir = repo(&format!("add-{name}"), &base);
        commit(&dir, &[(file, &text), (".gitattributes", attributes)]);
        assert_refused(&dir, file, said);
    }
}

fn assert_gated(dir: &Path, file: &str, label: &str) {
    let (code, v) = check(dir, "mallory");
    assert_eq!(code, 1, "{label}: {v}");
    let gated = v["findings"].as_array().unwrap().iter();
    let mut gated = gated.filter(|f| f["rule"] == "diff.decider-required");
    assert!(gated.any(|f| f["file"] == file), "{label}: {v}");
    let (code, v) = check(dir, "alice");
    assert_eq!(code, 0, "{label}: {v}");
}

/// Nothing but the attribute changes, and with it what is read: that is judged
/// as a change of the file, from what the base's checkout showed.
#[test]
fn a_file_that_leaves_an_attribute_is_judged_from_what_the_base_showed() {
    for (name, attribute) in [
        ("encoding", "working-tree-encoding=UTF-16LE"),
        ("filter", "filter=swap"),
    ] {
        let attributes = format!("{ADR} {attribute}\n");
        let dir = repo(
            &format!("remove-{name}"),
            &[(".urzua/config.yaml", CONFIG), (".gitattributes", "")],
        );
        // The commit holds Accepted, whatever its checkout shows.
        write(&dir, ADR, &record("Accepted"));
        git(&dir, &["add", ADR]);
        write(&dir, ".gitattributes", &attributes);
        git(&dir, &["add", ".gitattributes"]);
        git(&dir, &["commit", "-q", "-m", "attribute"]);
        git(&dir, &["tag", "-f", "start"]);
        for (how, edit) in [("alone", false), ("with an edit", true)] {
            git(&dir, &["checkout", "-q", "-f", "--detach", "start"]);
            write(&dir, ".gitattributes", "");
            git(&dir, &["add", ".gitattributes"]);
            git(&dir, &["commit", "-q", "-m", "without"]);
            git(&dir, &["rm", "-q", "--cached", ADR]);
            git(&dir, &["reset", "-q", "--hard"]);
            if edit {
                let text = format!("{}more\n", record("Accepted"));
                commit(&dir, &[(ADR, &text)]);
            }
            assert_gated(&dir, ADR, &format!("{name}, {how}"));
        }
        git(&dir, &["checkout", "-q", "-f", "--detach", "start"]);
        git(&dir, &["mv", ADR, "docs/adr/ADR-1-b.md"]);
        git(&dir, &["commit", "-q", "-m", "renamed"]);
        git(&dir, &["rm", "-r", "-q", "--cached", "docs"]);
        git(&dir, &["reset", "-q", "--hard"]);
        if name == "filter" {
            assert_refused(&dir, ADR, "`filter` driver");
        } else {
            assert_gated(&dir, "docs/adr/ADR-1-b.md", &format!("{name}, renamed"));
        }
    }
}

#[test]
fn an_attribute_on_a_gated_path_is_a_change_of_that_path() {
    let base = [
        (".urzua/config.yaml", CONFIG),
        (ADR, &record("Proposed")),
        ("ci/run.sh", "# $Id$\n"),
    ];
    let dir = repo("gated-path", &base);
    commit(&dir, &[(".gitattributes", "ci/** ident\n")]);
    let (code, v) = check(&dir, "mallory");
    assert_eq!(
        (code, v["findings"][0]["file"].as_str()),
        (1, Some("ci/run.sh")),
        "{v}"
    );
}

#[test]
fn line_endings_edits_and_files_nobody_reads_are_judged_as_before() {
    let base = [(".urzua/config.yaml", CONFIG), (ADR, &record("Proposed"))];
    let dir = repo("crlf", &base);
    commit(
        &dir,
        &[
            (".gitattributes", "* text eol=crlf\n"),
            (ADR, &record("Accepted")),
        ],
    );
    let on_disk = std::fs::read_to_string(dir.join(ADR)).unwrap();
    assert!(on_disk.contains("\r\n"), "{on_disk:?}");
    for (who, want) in [("alice", 0), ("mallory", 1)] {
        let (code, v) = check(&dir, who);
        assert_eq!(code, want, "{who}: {v}");
    }

    let dir = repo("edited", &base);
    write(&dir, ADR, &record("Accepted"));
    for (who, want) in [("alice", 0), ("mallory", 1)] {
        let (code, v) = check(&dir, who);
        assert_eq!(code, want, "an uncommitted edit, {who}: {v}");
    }

    let dir = repo("unread", &base);
    commit(
        &dir,
        &[
            (".gitattributes", "*.ps1 working-tree-encoding=UTF-16LE\n"),
            ("tools/a.ps1", "x\n"),
        ],
    );
    let (code, v) = check(&dir, "mallory");
    assert_eq!(code, 0, "{v}");
}

/// A pin of a whole file under a filter driver holds the hash of what the driver
/// gives, so the pin itself shows when that changes; any other attribute on
/// evidence is refused.
#[test]
fn evidence_under_a_filter_driver_keeps_its_pin_and_other_attributes_are_refused() {
    let text = "Accepted $Id$\n";
    for (attribute, want) in [("filter=swap", 0), ("ident", 2)] {
        let dir = repo(
            &format!("evidence-{want}"),
            &[(".urzua/config.yaml", CONFIG)],
        );
        commit(
            &dir,
            &[
                (".gitattributes", &format!("assets/** {attribute}\n")),
                ("assets/a.bin", text),
            ],
        );
        let shown = std::fs::read_to_string(dir.join("assets/a.bin")).unwrap();
        assert_ne!(shown, text);
        let hash = sha256(&shown);
        let pinned = record("Proposed").replace(
            "Status: Proposed\n",
            &format!("Status: Proposed\nRealized-by: code:assets/a.bin@sha256:{hash}\n"),
        );
        commit(&dir, &[(ADR, &pinned)]);
        let (code, v) = check(&dir, "alice");
        assert_eq!(code, want, "{attribute}: {v}");
    }
}
