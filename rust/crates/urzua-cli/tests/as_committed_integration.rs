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

/// `check --base` with no actors file, as a person runs it.
fn check_locally(dir: &Path) -> (i32, serde_json::Value) {
    let out = common::urzua()
        .args(["check", "--base", "start"])
        .current_dir(dir)
        .output()
        .unwrap();
    let v = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    (out.status.code().unwrap(), v)
}

fn gated(v: &serde_json::Value) -> Vec<&str> {
    let found = v["findings"].as_array().into_iter().flatten();
    found
        .filter(|f| f["rule"] == "diff.decider-required")
        .map(|f| f["file"].as_str().unwrap())
        .collect()
}

fn assert_refused_both_ways(dir: &Path, label: &str, said: &str) {
    for (how, (code, v)) in [
        ("pushed", check(dir, "alice")),
        ("local", check_locally(dir)),
    ] {
        assert_eq!(code, 2, "{label}, {how}: {v}");
        let error = v["error"].as_str().unwrap();
        assert!(error.contains(said), "{label}, {how}: {error}");
    }
}

/// Writes a file as it is, so that git looks at its content again instead of
/// trusting what the index remembers of it.
fn touch(dir: &Path, rel: &str) {
    let bytes = std::fs::read(dir.join(rel)).unwrap();
    std::fs::remove_file(dir.join(rel)).unwrap();
    std::fs::write(dir.join(rel), bytes).unwrap();
}

/// Checks everything out again, as a clone does.
fn check_out_again(dir: &Path) {
    git(dir, &["rm", "-r", "-q", "-f", "--cached", "."]);
    git(dir, &["reset", "-q", "--hard"]);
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

    let dir = repo("autocrlf", &base);
    git(&dir, &["config", "core.autocrlf", "true"]);
    commit(&dir, &[(ADR, &record("Accepted"))]);
    let on_disk = std::fs::read_to_string(dir.join(ADR)).unwrap();
    assert!(on_disk.contains("\r\n"), "{on_disk:?}");
    assert_eq!(check(&dir, "alice").0, 0);

    let dir = repo("edited", &base);
    write(&dir, ADR, &record("Accepted"));
    let (code, v) = check_locally(&dir);
    assert_eq!(
        (code, gated(&v)),
        (0, vec![ADR]),
        "an uncommitted edit: {v}"
    );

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

/// Attributes whose own file is checked out as something else than its blob.
const CONVERTED: &str =
    "* filter=swap\n*.yaml -filter\n.gitattributes -filter working-tree-encoding=UTF-16LE\n";

/// Stages `text` as the blob itself, whatever a clean of it would give.
fn add_as_it_is(dir: &Path, at: &str, text: &str) {
    write(dir, ".git/blob", text);
    let id = Command::new("git")
        .args(["hash-object", "-w", "--no-filters", ".git/blob"])
        .current_dir(dir)
        .output()
        .unwrap();
    let id = String::from_utf8(id.stdout).unwrap();
    let entry = format!("100644,{},{at}", id.trim());
    git(dir, &["update-index", "--add", "--cacheinfo", &entry]);
}

/// git takes attributes from the commit when it checks out, whatever kind of
/// entry holds them; what the working tree's own file says is not asked.
#[test]
fn attributes_are_the_commits_own_whatever_kind_of_entry_holds_them() {
    for (name, at, linked) in [
        ("root-link", ".gitattributes", true),
        ("dir-link", "docs/adr/.gitattributes", true),
        ("converted", ".gitattributes", false),
    ] {
        let dir = repo(
            &format!("kind-{name}"),
            &[(".urzua/config.yaml", CONFIG), (ADR, &record("Proposed"))],
        );
        write(&dir, ADR, &record("Accepted"));
        git(&dir, &["add", ADR]);
        if linked {
            std::os::unix::fs::symlink("*.md filter=swap", dir.join(at)).unwrap();
            git(&dir, &["add", at]);
        } else {
            add_as_it_is(&dir, at, CONVERTED);
        }
        git(&dir, &["commit", "-q", "-m", "c"]);
        check_out_again(&dir);
        let on_disk = std::fs::read_to_string(dir.join(ADR)).unwrap();
        assert!(on_disk.contains("Status: Proposed"), "{name}: {on_disk}");
        assert_refused_both_ways(&dir, name, ADR);
        touch(&dir, ADR);
        assert_refused_both_ways(&dir, &format!("{name}, touched"), ADR);
    }
}

#[test]
fn a_file_is_compared_whatever_its_name_holds() {
    let base = [(".urzua/config.yaml", CONFIG), (ADR, &*record("Proposed"))];
    for name in [
        "docs/adr/ADR-9-a\nb.md",
        "docs/adr/ADR-9-a\tb.md",
        "docs/adr/ADR-9-\"a\".md",
        "docs/adr/ADR-9-é[a]*.md",
    ] {
        let dir = repo("names", &base);
        let attributes = "docs/** filter=swap\n";
        write(&dir, name, &record("Accepted"));
        git(&dir, &["add", "-A"]);
        commit(&dir, &[(".gitattributes", attributes)]);
        let on_disk = std::fs::read_to_string(dir.join(name)).unwrap();
        assert!(on_disk.contains("Status: Proposed"), "{name}: {on_disk}");
        assert_refused_both_ways(&dir, name, name);
    }
}

/// macOS refuses to make a file whose name is not UTF-8 (`EILSEQ`).
#[cfg(not(target_os = "macos"))]
#[test]
fn a_file_whose_name_is_not_utf_8_is_refused() {
    use std::os::unix::ffi::OsStrExt;
    let base = [(".urzua/config.yaml", CONFIG), (ADR, &*record("Proposed"))];
    let dir = repo("bytes", &base);
    let name = std::ffi::OsStr::from_bytes(b"docs/adr/ADR-9-a\xff.md");
    std::fs::write(dir.join(name), record("Accepted")).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "c"]);
    assert_eq!(check(&dir, "alice").0, 2, "not UTF-8");
}

/// A run with an actors file judges a commit somebody pushed, so nothing it reads
/// may differ from it, edited or not.
#[test]
fn a_pushed_run_refuses_whatever_the_commit_does_not_hold() {
    let accepted = record("Accepted");
    type Edit = fn(&Path);
    let cases: [(&str, Edit, &str); 7] = [
        ("edit", |d| write(d, ADR, &record("Accepted")), "differs"),
        (
            "carriage-return",
            |d| write(d, ADR, &record("Proposed").replacen('\n', "\r", 2)),
            "differs",
        ),
        (
            "staged",
            |d| {
                write(d, "docs/adr/ADR-2-b.md", &record("Accepted"));
                git(d, &["add", "-A"]);
            },
            "does not hold it",
        ),
        (
            "missing",
            |d| std::fs::remove_file(d.join(ADR)).unwrap(),
            "the checkout does not",
        ),
        (
            "assumed",
            |d| {
                git(d, &["update-index", "--assume-unchanged", ADR]);
                write(d, ADR, &record("Accepted"));
            },
            "differs",
        ),
        (
            "skipped",
            |d| {
                git(d, &["update-index", "--skip-worktree", ADR]);
                write(d, ADR, &record("Accepted"));
            },
            "differs",
        ),
        (
            "sparse",
            |d| {
                git(d, &["sparse-checkout", "set", "--no-cone", "/*", "!/docs/"]);
                assert!(!d.join(ADR).exists());
            },
            "the checkout does not",
        ),
    ];
    for (name, edit, said) in cases {
        let dir = repo(
            &format!("pushed-{name}"),
            &[(".urzua/config.yaml", CONFIG), (ADR, &record("Proposed"))],
        );
        commit(&dir, &[(ADR, &record("Proposed").replace("T\n", "U\n"))]);
        edit(&dir);
        let (code, v) = check(&dir, "alice");
        assert_eq!(code, 2, "{name}: {v}");
        let error = v["error"].as_str().unwrap();
        for text in [said, "an uncommitted edit is refused", "docs/adr/ADR-"] {
            assert!(error.contains(text), "{name}: {error}");
        }
    }
    let dir = repo(
        "pushed-clean",
        &[(".urzua/config.yaml", CONFIG), (ADR, &record("Proposed"))],
    );
    commit(&dir, &[(ADR, &accepted)]);
    write(&dir, "unread.txt", "x\n");
    assert_eq!(check(&dir, "alice").0, 0);
    assert_eq!(check(&dir, "mallory").0, 1);
}

/// An index bit that hides an edit from git does not make the file as committed.
#[test]
fn an_edit_git_is_told_not_to_see_is_refused_in_a_local_run() {
    for bit in ["--assume-unchanged", "--skip-worktree"] {
        let base = [(".urzua/config.yaml", CONFIG), (ADR, &*record("Proposed"))];
        let dir = repo("bits", &base);
        git(&dir, &["update-index", bit, ADR]);
        write(&dir, ADR, &record("Accepted"));
        let (code, v) = check_locally(&dir);
        assert_eq!(code, 2, "{bit}: {v}");
    }
}

/// git lists no change of a record it was told to leave out, so nothing else would
/// say that the run did not judge it.
#[test]
fn a_record_git_leaves_out_of_the_checkout_is_refused_in_a_local_run() {
    type LeaveOut = fn(&Path);
    let ways: [(&str, LeaveOut); 2] = [
        ("sparse", |d| {
            git(d, &["sparse-checkout", "set", "--no-cone", "/*", "!/docs/"]);
        }),
        ("bit", |d| {
            git(d, &["update-index", "--skip-worktree", ADR]);
            std::fs::remove_file(d.join(ADR)).unwrap();
        }),
    ];
    for (name, leave_out) in ways {
        let dir = repo(
            &format!("left-out-{name}"),
            &[(".urzua/config.yaml", CONFIG), (ADR, &record("Proposed"))],
        );
        commit(&dir, &[(ADR, &record("Accepted"))]);
        leave_out(&dir);
        assert!(!dir.join(ADR).exists(), "{name}");
        assert_refused_both_ways(&dir, name, &format!("{ADR} (the commit holds it"));
        assert_refused_both_ways(&dir, name, "`git sparse-checkout disable`");
        git(&dir, &["sparse-checkout", "disable"]);
        let (code, v) = check_locally(&dir);
        assert_eq!((code, gated(&v)), (0, vec![ADR]), "{name}: {v}");
    }
}

#[test]
fn a_missing_record_git_takes_as_unchanged_is_refused_in_a_local_run() {
    let files = [(".urzua/config.yaml", CONFIG), (ADR, &*record("Proposed"))];
    let dir = repo("assumed-missing", &files);
    commit(&dir, &[(ADR, &record("Accepted"))]);
    git(&dir, &["update-index", "--assume-unchanged", ADR]);
    std::fs::remove_file(dir.join(ADR)).unwrap();
    assert_refused_both_ways(&dir, "assumed", &format!("{ADR} (the commit holds it"));
    let remedy = "git update-index --no-assume-unchanged";
    assert_refused_both_ways(&dir, "assumed", remedy);
    git(&dir, &["update-index", "--no-assume-unchanged", ADR]);
    let (code, v) = check_locally(&dir);
    assert_eq!(code, 0, "an edit is judged: {v}");
}

#[test]
fn a_reason_many_records_share_is_said_once() {
    let dir = repo("many", &[(".urzua/config.yaml", CONFIG)]);
    for n in 1..=7 {
        write(&dir, &format!("docs/adr/ADR-{n}-a.md"), &record("Proposed"));
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "c"]);
    git(
        &dir,
        &["sparse-checkout", "set", "--no-cone", "/*", "!/docs/"],
    );
    for (code, v) in [check(&dir, "alice"), check_locally(&dir)] {
        assert_eq!(code, 2, "{v}");
        let error = v["error"].as_str().unwrap();
        assert_eq!(error.matches("sparse-checkout disable").count(), 1, "{v}");
        assert!(error.contains("docs/adr/ADR-5-a.md and 2 more ("), "{v}");
        assert!(!error.contains("ADR-6"), "{v}");
    }
}

/// Only what git was told to leave out is refused, and only a record.
#[test]
fn a_record_deleted_by_hand_and_another_file_left_out_are_judged_as_before() {
    let dir = repo(
        "deleted-by-hand",
        &[
            (".urzua/config.yaml", CONFIG),
            (ADR, &record("Accepted")),
            ("other/a.md", "x\n"),
        ],
    );
    git(
        &dir,
        &["sparse-checkout", "set", "--no-cone", "/*", "!/other/"],
    );
    assert!(!dir.join("other/a.md").exists());
    assert_eq!(check_locally(&dir).0, 0);
    std::fs::remove_file(dir.join(ADR)).unwrap();
    for stage in [false, true] {
        if stage {
            git(&dir, &["rm", "-q", "--cached", ADR]);
        }
        let (code, v) = check_locally(&dir);
        assert_eq!((code, gated(&v)), (0, vec![ADR]), "staged {stage}: {v}");
    }
}

/// A checkout made from the base and moved to the head keeps the files whose
/// blobs did not change as the base's attributes made them.
#[test]
fn a_checkout_moved_from_the_base_is_not_taken_for_an_edit() {
    let dir = repo("moved", &[(".urzua/config.yaml", CONFIG)]);
    write(&dir, ADR, &record("Accepted"));
    git(&dir, &["add", ADR]);
    write(&dir, ".gitattributes", "docs/** filter=swap\n");
    git(&dir, &["add", ".gitattributes"]);
    git(&dir, &["commit", "-q", "-m", "attribute"]);
    git(&dir, &["tag", "-f", "start"]);
    check_out_again(&dir);
    write(&dir, ".gitattributes", "");
    git(&dir, &["add", ".gitattributes"]);
    git(&dir, &["commit", "-q", "-m", "without"]);
    let on_disk = std::fs::read_to_string(dir.join(ADR)).unwrap();
    assert!(on_disk.contains("Status: Proposed"), "{on_disk}");
    assert_refused_both_ways(&dir, "moved", ADR);
}

/// A gated path no rule reads: that its checkout is the base's content again does
/// not take the committed change off the list.
#[test]
fn a_committed_change_is_listed_whatever_its_checkout_holds() {
    let base = [
        (".urzua/config.yaml", CONFIG),
        (ADR, &*record("Proposed")),
        ("ci/run.sh", "Proposed\n"),
    ];
    let dir = repo("listed", &base);
    write(&dir, "ci/run.sh", "Accepted\n");
    git(&dir, &["add", "-A"]);
    add_as_it_is(&dir, ".gitattributes", CONVERTED);
    git(&dir, &["commit", "-q", "-m", "c"]);
    check_out_again(&dir);
    let on_disk = std::fs::read_to_string(dir.join("ci/run.sh")).unwrap();
    assert_eq!(on_disk, "Proposed\n");
    touch(&dir, "ci/run.sh");
    let (code, v) = check(&dir, "mallory");
    assert_eq!((code, gated(&v)), (1, vec!["ci/run.sh"]), "{v}");
    let (_, v) = check_locally(&dir);
    assert_eq!(gated(&v), ["ci/run.sh"], "{v}");
}

/// A local edit can put the base's content back; that is no checkout's doing.
#[test]
fn a_committed_change_undone_by_hand_is_judged_as_an_edit() {
    let base = [(".urzua/config.yaml", CONFIG), (ADR, &*record("Proposed"))];
    let dir = repo("undone", &base);
    commit(&dir, &[(ADR, &record("Accepted"))]);
    assert_eq!(gated(&check_locally(&dir).1), [ADR]);
    write(&dir, ADR, &record("Proposed"));
    let (code, v) = check_locally(&dir);
    assert_eq!((code, gated(&v)), (0, vec![]), "{v}");
}

/// Only a driver alone is left to the pin: beside it another attribute is not.
#[test]
fn evidence_under_a_driver_and_another_attribute_is_refused() {
    let dir = repo("both", &[(".urzua/config.yaml", CONFIG)]);
    let text = "x $Id$\n";
    let rule = "assets/** filter=swap ident\n";
    commit(&dir, &[(".gitattributes", rule), ("assets/a.bin", text)]);
    let shown = std::fs::read_to_string(dir.join("assets/a.bin")).unwrap();
    assert_ne!(shown, text);
    let pin = format!("Realized-by: code:assets/a.bin@sha256:{}\n", sha256(&shown));
    let pinned =
        record("Proposed").replace("Status: Proposed\n", &format!("Status: Proposed\n{pin}"));
    commit(&dir, &[(ADR, &pinned)]);
    assert_refused_both_ways(&dir, "both", "assets/a.bin");
}

#[test]
fn the_issue_snapshot_is_compared_too() {
    let config = CONFIG.replace(
        "diff.decider-required: error",
        "diff.decider-required: error, citation.issue-exists: {level: error, reference_sections: [References], issue_refs: {snapshot: refs.json, repository: o/r, forms: [number]}}",
    );
    let dir = repo(
        "snapshot",
        &[(".urzua/config.yaml", &config), (ADR, &record("Proposed"))],
    );
    commit(
        &dir,
        &[
            (".gitattributes", "refs.json ident\n"),
            ("refs.json", "{\"note\": \"$Id$\"}\n"),
        ],
    );
    assert_refused_both_ways(&dir, "snapshot", "refs.json");
}

fn with_claims(config: &str) -> String {
    config.replace(
        "diff.decider-required: error",
        "diff.decider-required: error, claim.status-agreement: {level: error, claim_paths: [notes], closed_statuses: [Accepted]}",
    )
}

/// What an earlier step wrote decides nothing where it is no record, the
/// configuration or the input of a gate or a waiver, git-ignored or not.
#[test]
fn a_file_the_commit_does_not_hold_refuses_only_where_it_decides_something() {
    let config = with_claims(CONFIG);
    let files = [
        (".urzua/config.yaml", &*config),
        (".gitignore", "docs/adr/index.md\nnode_modules\n"),
        (ADR, &*record("Proposed")),
        ("notes/a.md", "x\n"),
    ];
    let dir = repo("generated", &files);
    commit(&dir, &[(ADR, &record("Accepted"))]);
    for name in [
        "docs/adr/index.md",
        "docs/adr/README.md",
        "docs/adr/ADR-7-draft.md",
        "notes/node_modules/x/README.md",
        "notes/generated.md",
    ] {
        write(&dir, name, "x\n");
    }
    let (code, v) = check(&dir, "alice");
    assert_eq!(code, 0, "{v}");
    assert_eq!(check(&dir, "mallory").0, 1);

    write(&dir, "docs/adr/ADR-7-draft.md", &record("Proposed"));
    git(&dir, &["add", "docs/adr/ADR-7-draft.md"]);
    let (code, v) = check(&dir, "alice");
    assert_eq!(code, 2, "a staged record: {v}");
    let error = v["error"].as_str().unwrap();
    for said in ["ADR-7-draft.md (the commit does not hold it)", "remove"] {
        assert!(error.contains(said), "{error}");
    }
    git(&dir, &["rm", "-q", "-f", "docs/adr/ADR-7-draft.md"]);

    write(&dir, ".urzua/templates/waiver.md", "# T\n");
    let (code, v) = check(&dir, "alice");
    assert_eq!(code, 2, "the waiver template: {v}");
    assert!(v["error"].as_str().unwrap().contains("templates/waiver.md"));
}

/// A repository whose claims are in the submodule `notes`, and its record
/// directory `docs/rfc` one too.
fn with_submodules(name: &str, inner: &[(&str, &str)]) -> (common::TempDir, common::TempDir) {
    let sub = repo(&format!("{name}-sub"), inner);
    let config = with_claims(CONFIG).replace(
        "record_types:\n",
        "record_types:\n  rfc:\n    dir: docs/rfc\n    required_fields: [Status]\n    statuses: {values: [Proposed, Accepted]}\n",
    );
    let files = [
        (".urzua/config.yaml", &*config),
        (ADR, &*record("Proposed")),
    ];
    let dir = repo(name, &files);
    for at in ["notes", "docs/rfc"] {
        let url = sub.path().to_str().unwrap();
        let add = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
        git(&dir, &[&add[..], &["add", url, at]].concat());
    }
    git(&dir, &["commit", "-q", "-m", "submodules"]);
    git(&dir, &["tag", "-f", "start"]);
    write(&dir, ADR, &record("Accepted"));
    git(&dir, &["commit", "-q", "-a", "-m", "accepted"]);
    (dir, sub)
}

#[test]
fn a_file_in_a_submodule_is_compared_with_the_commit_named_for_it() {
    let files = [("a.md", "a\n"), ("RFC-1-x.md", &*record("Accepted"))];
    let (dir, _sub) = with_submodules("submodule", &files);
    for (who, want) in [("alice", 0), ("mallory", 1)] {
        let (code, v) = check(&dir, who);
        assert_eq!(code, want, "{who}: {v}");
        assert_eq!(v["files_examined"], 1, "no record is read there: {v}");
    }
    assert_eq!(check_locally(&dir).0, 0);
    write(&dir, "notes/generated/README.md", "x\n");
    write(&dir, "notes/a.md", "a\r\n");
    let (code, v) = check(&dir, "alice");
    assert_eq!(code, 0, "neither is another content of the commit: {v}");

    write(&dir, "notes/a.md", "b\n");
    let said = "notes/a.md (it differs from the commit of its submodule)";
    assert_refused_both_ways(&dir, "edited", said);
    git(&dir.join("notes"), &["commit", "-q", "-a", "-m", "b"]);
    assert_refused_both_ways(&dir, "moved", "git submodule update");
    git(&dir, &["add", "notes"]);
    git(&dir, &["commit", "-q", "-m", "moved"]);
    let (code, v) = check(&dir, "alice");
    assert_eq!(code, 0, "the pointer names it: {v}");

    let git_file = dir.join("notes/.git");
    std::fs::remove_file(git_file).unwrap();
    assert_refused_both_ways(&dir, "no repository", "not checked out");
}

#[test]
fn a_submodules_own_attributes_hide_nothing() {
    let files = [("a.md", "x $Id$\n"), (".gitattributes", "*.md ident\n")];
    let (dir, _sub) = with_submodules("sub-attributes", &files);
    assert_refused_both_ways(&dir, "ident", "notes/a.md (it differs");
}
