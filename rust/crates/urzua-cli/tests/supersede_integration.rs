//! `urzua supersede <OLD> --with <NEW>` (`ADR-117` part 2) through the binary:
//! preview and apply, the refusals, the `authority` gates, both files or
//! neither, and what `urzua check` says afterwards.
//!
//! Verifies: SPEC-2

mod common;

use std::path::Path;

const OLD: &str = "docs/adr/ADR-1-old.md";
const NEW: &str = "docs/adr/ADR-2-new.md";
const THIRD: &str = "docs/adr/ADR-3-third.md";
const NOTE: &str = "docs/note/NOTE-1-n.md";
const ALL: &[&str] = &[OLD, NEW, THIRD, NOTE];

/// How a type links a replacement and what it replaced.
#[derive(Clone, Copy)]
struct Links {
    name: &'static str,
    fields: &'static str,
    pair: &'static str,
    forward: &'static str,
    inverse: &'static str,
}

const ONE: Links = Links {
    name: "one",
    fields: "known_fields: [Swap]\n    relation_fields: {supersession: Swap}",
    pair: "",
    forward: "Swap",
    inverse: "Swap",
};

const TWO: Links = Links {
    name: "two",
    fields: "known_fields: [Replaces, Replaced-by]\n    relation_fields: {supersession: Replaces}",
    pair: "relation_pairs:\n  - {name: replacement, forward: Replaces, inverse: Replaced-by, reciprocity: required}\n",
    forward: "Replaces",
    inverse: "Replaced-by",
};

const KEY: &str = ", superseded: Superseded";
const LIFECYCLE: &str = "values: [Proposed, Accepted, Rejected, Superseded, Retired], success: [Accepted], failure: [Rejected, Superseded, Retired], initial: [Proposed], transitions: {Proposed: [Accepted, Rejected], Accepted: [Superseded, Retired]}";

/// A decision type and a second one, `note`, that links as it does.
fn config(links: Links, key: &str, extra: &str) -> String {
    let types: String = ["adr", "note"]
        .iter()
        .map(|t| {
            format!(
                "  {t}:\n    dir: docs/{t}\n    required_fields: [Status]\n    {}\n    statuses: {{{LIFECYCLE}{key}}}\n",
                links.fields
            )
        })
        .collect();
    format!(
        "schema_version: 2\nrules:\n  relation.supersession-reciprocity: error\n  status.undeclared-value: error\n  header.field-set-consistency: error\n{}{extra}record_types:\n{types}",
        links.pair
    )
}

fn record(n: u32, status: &str, fields: &str) -> String {
    format!("---\nStatus: {status}\n{fields}---\n# {n} - T\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Filed. | **structural** |\n")
}

fn repo(name: &str, config: &str, files: &[(&str, String)]) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-supersede-{name}"));
    for d in ["docs/adr", "docs/note", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
        std::fs::write(dir.join(d).join(".gitkeep"), "").unwrap();
    }
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    for (path, text) in files {
        std::fs::write(dir.join(path), text).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["add", "-A"]);
    dir
}

fn json(out: &std::process::Output) -> (i32, serde_json::Value) {
    let report =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("not JSON ({e}): {out:?}"));
    common::assert_next_action_agrees(&report);
    assert!(out.stderr.is_empty(), "{out:?}");
    (out.status.code().unwrap(), report)
}

fn run(dir: &Path, args: &[&str]) -> (i32, serde_json::Value) {
    json(
        &common::urzua()
            .args(args)
            .current_dir(dir)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap(),
    )
}

const WHY: &str = "the maintainer said: use the new one";

fn apply(dir: &Path, old: &str, new: &str) -> (i32, serde_json::Value) {
    run(
        dir,
        &[
            "supersede",
            old,
            "--with",
            new,
            "--apply",
            "--by",
            "ana",
            "--actor",
            "agent",
            "--reason",
            WHY,
        ],
    )
}

fn text(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap_or_default()
}

fn all(dir: &Path) -> Vec<String> {
    ALL.iter().map(|f| text(dir, f)).collect()
}

fn assert_clean(dir: &Path, what: &str) {
    let (code, report) = run(dir, &["check", "--fail-on", "warning"]);
    assert_eq!(
        (code, &report["findings"]),
        (0, &serde_json::json!([])),
        "{what}: {report}"
    );
}

/// Every half-done state of an accepted replacement is completed in one run, and
/// a second run changes no byte.
#[test]
fn whatever_is_missing_is_completed_and_a_second_run_changes_nothing() {
    for links in [ONE, TWO] {
        let old_link = format!("{}: ADR-2\n", links.inverse);
        let new_link = format!("{}: ADR-1\n", links.forward);
        for (old_status, old_fields, new_fields) in [
            ("Accepted", "", ""),
            ("Accepted", "", new_link.as_str()),
            ("Accepted", old_link.as_str(), ""),
            ("Accepted", old_link.as_str(), new_link.as_str()),
            ("Superseded", "", ""),
            ("Superseded", "", new_link.as_str()),
            ("Superseded", old_link.as_str(), ""),
            ("Superseded", old_link.as_str(), new_link.as_str()),
        ] {
            let what = format!("{} {old_status} {old_fields:?} {new_fields:?}", links.name);
            let dir = repo(
                "complete",
                &config(links, KEY, ""),
                &[
                    (OLD, record(1, old_status, old_fields)),
                    (NEW, record(2, "Accepted", new_fields)),
                ],
            );
            let (code, report) = apply(&dir, "ADR-1", "ADR-2");
            let complete =
                old_status == "Superseded" && !old_fields.is_empty() && !new_fields.is_empty();
            let expected = if complete { "ok" } else { "applied" };
            assert_eq!(
                (code, report["status"].as_str()),
                (0, Some(expected)),
                "{what}: {report}"
            );
            assert!(text(&dir, OLD).contains("\nStatus: Superseded\n"), "{what}");
            assert!(
                text(&dir, OLD).contains(&format!("\n{old_link}")),
                "{what}: {}",
                text(&dir, OLD)
            );
            assert!(text(&dir, NEW).contains("\nStatus: Accepted\n"), "{what}");
            assert!(text(&dir, NEW).contains(&format!("\n{new_link}")), "{what}");
            assert_clean(&dir, &what);
            let once = all(&dir);
            let (code, report) = apply(&dir, "ADR-1", "ADR-2");
            assert_eq!(
                (code, report["status"].as_str(), &report["writes"]),
                (0, Some("ok"), &serde_json::json!([])),
                "{what}: {report}"
            );
            assert_eq!(all(&dir), once, "{what}");
        }
    }
}

#[test]
fn a_proposal_is_the_only_record_written_until_it_is_accepted() {
    for links in [ONE, TWO] {
        let dir = repo(
            "proposal",
            &config(links, KEY, ""),
            &[
                (OLD, record(1, "Accepted", "")),
                (NEW, record(2, "Proposed", "")),
            ],
        );
        let before = text(&dir, OLD);
        let (code, report) = apply(&dir, "ADR-1", "ADR-2");
        assert_eq!((code, &report["proposal"]), (0, &true.into()), "{report}");
        assert_eq!(report["writes"].as_array().unwrap().len(), 1, "{report}");
        assert_eq!(text(&dir, OLD), before, "{}", links.name);
        let new = text(&dir, NEW);
        assert!(
            new.contains(&format!("\n{}: ADR-1\n", links.forward)),
            "{new}"
        );
        let (code, checked) = run(&dir, &["check", "--fail-on", "warning"]);
        assert_eq!(code, 0, "a pending claim is information: {checked}");
        let (_, again) = apply(&dir, "ADR-1", "ADR-2");
        assert_eq!(again["status"], "ok", "{again}");
        assert!(
            again["notices"][0]["message"]
                .as_str()
                .unwrap()
                .contains("run the same command again once ADR-2 is accepted"),
            "{again}"
        );
        assert_eq!(text(&dir, NEW), new);

        std::fs::write(
            dir.join(NEW),
            new.replace("Status: Proposed", "Status: Accepted"),
        )
        .unwrap();
        let (code, report) = apply(&dir, "ADR-1", "ADR-2");
        assert_eq!(code, 0, "{report}");
        assert_clean(&dir, links.name);
    }
}

#[test]
fn a_replacement_since_superseded_itself_still_replaces() {
    let dir = repo(
        "chain",
        &config(TWO, KEY, ""),
        &[
            (OLD, record(1, "Accepted", "")),
            (NEW, record(2, "Superseded", "Replaced-by: ADR-3\n")),
            (THIRD, record(3, "Accepted", "Replaces: ADR-2\n")),
        ],
    );
    let (code, report) = apply(&dir, "ADR-1", "ADR-2");
    assert_eq!(code, 0, "{report}");
    assert!(text(&dir, OLD).contains("Status: Superseded\n"));
    assert_clean(&dir, "chain");
}

#[test]
fn a_second_replacement_goes_beside_the_first_and_may_be_of_another_type() {
    let dir = repo(
        "second",
        &config(TWO, KEY, ""),
        &[
            (OLD, record(1, "Accepted", "")),
            (NEW, record(2, "Accepted", "")),
            (NOTE, record(1, "Accepted", "")),
        ],
    );
    assert_eq!(apply(&dir, "ADR-1", "ADR-2").0, 0);
    let (code, report) = apply(&dir, "ADR-1", "NOTE-1");
    assert_eq!(code, 0, "{report}");
    assert!(
        text(&dir, OLD).contains("\nReplaced-by: ADR-2, NOTE-1\n"),
        "{}",
        text(&dir, OLD)
    );
    assert_clean(&dir, "second");
}

#[test]
fn a_preview_lists_the_edits_writes_nothing_and_gives_the_apply_form() {
    let dir = repo(
        "preview",
        &config(TWO, KEY, ""),
        &[
            (OLD, record(1, "Accepted", "")),
            (NEW, record(2, "Accepted", "")),
        ],
    );
    let before = all(&dir);
    let (code, report) = run(&dir, &["supersede", OLD, "--with", "ADR-0002"]);
    assert_eq!(
        (code, report["status"].as_str(), report["mode"].as_str()),
        (0, Some("repairs-available"), Some("detect")),
        "{report}"
    );
    assert_eq!(all(&dir), before);
    let argv = report["next_action_argv"].as_array().unwrap();
    assert_eq!(
        argv[..8],
        [
            "urzua",
            "supersede",
            "ADR-1",
            "--with",
            "ADR-2",
            "--apply",
            "--actor",
            "agent"
        ]
    );
    assert_eq!(report["next_action_inputs"][0]["flag"], "--reason");
    let edits: Vec<(&str, &str, &str)> = report["writes"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|w| w["edits"].as_array().unwrap())
        .map(|e| {
            (
                e["field"].as_str().unwrap(),
                e["current_value"].as_str().unwrap(),
                e["value"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        edits,
        [
            ("Replaces", "", "ADR-1"),
            ("Replaced-by", "", "ADR-2"),
            ("Status", "Accepted", "Superseded")
        ]
    );
}

#[test]
fn an_apply_needs_a_reason_and_writes_an_attributed_row_on_each_record() {
    let files = [
        (OLD, record(1, "Accepted", "")),
        (NEW, record(2, "Accepted", "")),
    ];
    let dir = repo("rows", &config(TWO, KEY, ""), &files);
    let before = all(&dir);
    let base = ["supersede", "ADR-1", "--with", "ADR-2"];
    for extra in [
        &["--apply"][..],
        &["--apply", "--reason", " "],
        &["--apply", "--reason", "a | b"],
        &["--reason", "x"],
        &["--by", "ana"],
        &["--actor", "agent"],
        &["--as-of", "2026-01-01"],
    ] {
        let (code, report) = run(&dir, &[&base[..], extra].concat());
        assert_eq!(
            (code, &report["error_kinds"]),
            (2, &serde_json::json!(["usage"])),
            "{extra:?}: {report}"
        );
        assert_eq!(all(&dir), before, "{extra:?}");
    }
    let (_, report) = apply(&dir, "ADR-1", "ADR-2");
    assert_eq!(report["mode"], "apply");
    assert_eq!(report["reason"], WHY);
    assert_eq!(report["identity"]["name"], "ana", "{report}");
    assert_eq!(report["identity"]["actor"], "agent", "{report}");
    assert_eq!(report["next_action"], "urzua check");
    for (file, says) in [
        (OLD, "superseded by ADR-2 (Status 'Accepted')"),
        (NEW, "supersedes ADR-1 (Status 'Accepted')"),
    ] {
        let text = text(&dir, file);
        let row = text.lines().last().unwrap();
        for part in ["(by ana, identity: asserted, actor: agent)", says, WHY] {
            assert!(row.contains(part), "{part}: {row}");
        }
    }
    assert!(text(&dir, OLD).contains("`Status` `Accepted` -> `Superseded`"));
}

/// Each refusal: exit 2, its kind and words, and no byte written.
#[test]
fn a_refused_supersession_says_why_and_writes_nothing() {
    let accepted = || record(1, "Accepted", "");
    let with = |old: String, new: String| vec![(OLD, old), (NEW, new)];
    let same_type = config(TWO, KEY, "").replace(
        "reciprocity: required",
        "reciprocity: required, cross_type: false",
    );
    let items = config(TWO, "", "").replace(
        "Accepted: [Superseded, Retired]}}",
        "Accepted: [Superseded, Retired]}, delivery: {delivered_tiers: [Verified], unevidenced_tiers: [\"Not started\"], not_done: [Proposed], set_status: Accepted, items: {section: Done means, clause_separator: \" — \", evidence_marker: \"evidence:\", waiver_marker: \"waived:\", partial_status: Proposed, waiver_categories: [{name: none}]}}}",
    ).replace(
        "required_fields: [Status]",
        "required_fields: [Status]\n    sections: {from: headings, required: [{name: Done means}]}",
    );
    for (name, config, files, pair, kind, says) in [
        (
            "rejected",
            config(TWO, KEY, ""),
            with(accepted(), record(2, "Rejected", "")),
            ("ADR-1", "ADR-2"),
            "usage",
            "ADR-2 was rejected",
        ),
        (
            "retired",
            config(TWO, KEY, ""),
            with(accepted(), record(2, "Retired", "")),
            ("ADR-1", "ADR-2"),
            "usage",
            "ADR-2 is retired",
        ),
        (
            "unreachable",
            config(TWO, KEY, ""),
            with(record(1, "Retired", ""), record(2, "Accepted", "")),
            ("ADR-1", "ADR-2"),
            "usage",
            "do not allow a move from 'Retired' to 'Superseded'",
        ),
        (
            "never",
            config(TWO, KEY, ""),
            with(record(1, "Proposed", ""), record(2, "Accepted", "")),
            ("ADR-1", "ADR-2"),
            "usage",
            "ADR-1 was never accepted",
        ),
        (
            "no-key",
            config(TWO, "", ""),
            with(accepted(), record(2, "Accepted", "")),
            ("ADR-1", "ADR-2"),
            "config",
            "type 'adr' declares no `statuses.superseded`",
        ),
        (
            "items",
            items,
            with(accepted(), record(2, "Accepted", "")),
            ("ADR-1", "ADR-2"),
            "usage",
            "`urzua fix` writes the status",
        ),
        (
            "same",
            config(TWO, KEY, ""),
            with(accepted(), record(2, "Accepted", "")),
            ("ADR-1", OLD),
            "usage",
            "ADR-1 cannot replace itself",
        ),
        (
            "unknown-old",
            config(TWO, KEY, ""),
            with(accepted(), record(2, "Accepted", "")),
            ("ADR-9", "ADR-2"),
            "usage",
            "'ADR-9' is no record",
        ),
        (
            "unknown-new",
            config(TWO, KEY, ""),
            with(accepted(), record(2, "Accepted", "")),
            ("ADR-1", "ADR-9"),
            "usage",
            "'ADR-9' is no record",
        ),
        (
            "cross-type",
            same_type,
            vec![(OLD, accepted()), (NOTE, record(1, "Accepted", ""))],
            ("ADR-1", "NOTE-1"),
            "config",
            "does not let",
        ),
        (
            "shared-id",
            config(TWO, KEY, ""),
            vec![
                (OLD, accepted()),
                (NEW, record(2, "Accepted", "")),
                ("docs/adr/ADR-2-other.md", record(2, "Accepted", "")),
            ],
            ("ADR-1", "ADR-2"),
            "usage",
            "more than one record has the id",
        ),
    ] {
        let dir = repo(name, &config, &files);
        let before = all(&dir);
        for preview in [true, false] {
            let (code, report) = if preview {
                run(&dir, &["supersede", pair.0, "--with", pair.1])
            } else {
                apply(&dir, pair.0, pair.1)
            };
            assert_eq!(
                (code, report["status"].as_str()),
                (2, Some("not-run")),
                "{name}: {report}"
            );
            assert_eq!(
                report["error_kinds"],
                serde_json::json!([kind]),
                "{name}: {report}"
            );
            assert!(
                report["error"].as_str().unwrap().contains(says),
                "{name}: {report}"
            );
            assert_eq!(all(&dir), before, "{name}");
        }
    }
}

/// A `gh` that verifies the login `ana`, and `urzua` under it.
fn as_ana(dir: &Path, args: &[&str]) -> (i32, serde_json::Value) {
    use std::os::unix::fs::PermissionsExt;
    let bin = dir.join(".git/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("gh"), "#!/bin/sh\necho ana\n").unwrap();
    std::fs::set_permissions(bin.join("gh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut path = bin.into_os_string();
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    json(
        &common::urzua()
            .args(args)
            .env("PATH", path)
            .current_dir(dir)
            .output()
            .unwrap(),
    )
}

/// A gate on the status or on either file holds the whole supersession for its
/// decider; nobody else's run writes a byte.
#[test]
fn a_gated_move_is_only_its_deciders_to_apply() {
    for gate in [
        "type: adr, to: [Superseded]",
        "paths: [docs/adr/ADR-1-old.md]",
        "paths: [docs/adr/ADR-2-new.md]",
    ] {
        let authority = format!(
            "authority:\n  deciders:\n    board: {{logins: [ana]}}\n  gates:\n    - {{{gate}, by: board}}\n"
        );
        let dir = repo(
            "gate",
            &config(TWO, KEY, &authority),
            &[
                (OLD, record(1, "Accepted", "")),
                (NEW, record(2, "Accepted", "")),
            ],
        );
        let before = all(&dir);
        let (code, preview) = run(&dir, &["supersede", "ADR-1", "--with", "ADR-2"]);
        assert_eq!(code, 0, "{gate}: {preview}");
        assert!(preview["next_action"].is_null(), "{gate}: {preview}");
        assert!(
            preview["notices"]
                .to_string()
                .contains("only group 'board' (ana)"),
            "{gate}: {preview}"
        );
        let command = |actor: &'static str| {
            [
                "supersede",
                "ADR-1",
                "--with",
                "ADR-2",
                "--apply",
                "--actor",
                actor,
                "--reason",
                WHY,
            ]
        };
        for (what, (code, report)) in [
            ("an asserted name", apply(&dir, "ADR-1", "ADR-2")),
            ("an agent under her login", as_ana(&dir, &command("agent"))),
        ] {
            assert_eq!(code, 2, "{gate}, {what}: {report}");
            assert!(
                report["error"]
                    .as_str()
                    .unwrap()
                    .contains("only group 'board'"),
                "{gate}, {what}: {report}"
            );
            assert_eq!(all(&dir), before, "{gate}, {what}");
        }
        let (code, report) = as_ana(&dir, &command("human"));
        assert_eq!(code, 0, "{gate}: {report}");
        assert!(text(&dir, OLD).contains("Status: Superseded\n"), "{gate}");
    }
}

/// `fix`'s rule: a type that requires a log refuses a record without one, and a
/// type that requires none takes the edits alone.
#[test]
fn a_record_without_a_revision_log_is_handled_as_fix_handles_it() {
    let bare = "---\nStatus: Accepted\n---\n# 1 - T\n".to_string();
    let files = [(OLD, bare), (NEW, record(2, "Accepted", ""))];
    let dir = repo("no-log", &config(TWO, KEY, ""), &files);
    let before = all(&dir);
    let (code, report) = apply(&dir, "ADR-1", "ADR-2");
    assert_eq!(code, 2, "{report}");
    assert!(
        report["error"].as_str().unwrap().contains("Revision log"),
        "{report}"
    );
    assert_eq!(all(&dir), before, "the other record is not written either");

    let free = config(TWO, KEY, "").replace(
        "required_fields: [Status]",
        "required_fields: [Status]\n    revision_log: {required: false}",
    );
    let dir = repo("log-free", &free, &files);
    let (code, report) = apply(&dir, "ADR-1", "ADR-2");
    assert_eq!(code, 0, "{report}");
    assert_eq!(
        text(&dir, OLD),
        "---\nStatus: Superseded\nReplaced-by: ADR-2\n---\n# 1 - T\n"
    );
}

/// `BUG-325`: where no log is required, the record that has one takes its row
/// and the one that has none is named.
#[test]
fn a_log_that_is_not_required_takes_its_row_and_a_missing_one_is_said() {
    let free = config(TWO, KEY, "").replace(
        "required_fields: [Status]",
        "required_fields: [Status]\n    revision_log: {required: false}",
    );
    let bare = "---\nStatus: Accepted\n---\n# 1 - T\n".to_string();
    let files = [(OLD, bare), (NEW, record(2, "Accepted", ""))];
    let dir = repo("log-mixed", &free, &files);
    let (code, report) = apply(&dir, "ADR-1", "ADR-2");
    assert_eq!(code, 0, "{report}");
    assert!(text(&dir, NEW).contains("Tool-authored"), "{report}");
    let notice = report["notices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["subject"] == "revision-log-absent")
        .unwrap_or_else(|| panic!("no notice: {report}"));
    assert_eq!(notice["detail"]["records"], serde_json::json!([OLD]));
}

/// The second file cannot be written: the first is put back.
#[test]
fn a_write_that_fails_leaves_neither_record_changed() {
    use std::os::unix::fs::PermissionsExt;
    let dir = repo(
        "half",
        &config(TWO, KEY, ""),
        &[
            (OLD, record(1, "Accepted", "")),
            (NEW, record(2, "Accepted", "")),
        ],
    );
    let before = all(&dir);
    for file in [OLD, NEW] {
        let path = dir.join(file);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
        let (code, report) = apply(&dir, "ADR-1", "ADR-2");
        assert_eq!(
            (code, &report["error_kinds"]),
            (2, &serde_json::json!(["environment"])),
            "{file}: {report}"
        );
        assert!(
            report["error"]
                .as_str()
                .unwrap()
                .contains("neither record is changed"),
            "{report}"
        );
        assert_eq!(all(&dir), before, "{file}");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
}

const LINKS_READ: &str = "rules:\n  identity.record-symlink-escapes: off\n";

/// Where the configuration reads records through links, two names of one file
/// are refused in the preview and the apply, whichever of the two is the link.
#[test]
fn two_records_that_are_one_file_are_refused_before_a_write() {
    let config = config(TWO, KEY, "").replace("rules:\n", LINKS_READ);
    let dir = repo(
        "one-file",
        &config,
        &[
            (NEW, record(2, "Accepted", "")),
            (THIRD, record(3, "Accepted", "")),
        ],
    );
    std::os::unix::fs::symlink("ADR-2-new.md", dir.join(OLD)).unwrap();
    common::git(&dir, &["add", "-A"]);
    let before = all(&dir);
    let refused = |(code, report): (i32, serde_json::Value), first: &str, second: &str| {
        assert_eq!(
            (code, &report["error_kinds"]),
            (2, &serde_json::json!(["environment"])),
            "{report}"
        );
        let error = report["error"].as_str().unwrap();
        assert!(
            error.contains(&format!("{first} and {second} are one file")),
            "{error}"
        );
        assert!(error.contains("neither record is changed"), "{error}");
        assert_eq!(all(&dir), before);
    };
    for (old, new, first, second) in [("ADR-1", "ADR-2", OLD, NEW), ("ADR-2", "ADR-1", NEW, OLD)] {
        refused(apply(&dir, old, new), first, second);
        refused(run(&dir, &["supersede", old, "--with", new]), first, second);
    }

    let (code, report) = apply(&dir, "ADR-1", "ADR-3");
    assert_eq!(
        (code, &report["status"]),
        (0, &"applied".into()),
        "{report}"
    );
    assert!(text(&dir, NEW).contains("Status: Superseded\nReplaced-by: ADR-3\n"));
}

/// Each write makes a file of its own, so two hard-linked records each keep
/// their own edit.
#[test]
fn hard_linked_records_each_take_their_own_edit() {
    let dir = repo(
        "hard-link",
        &config(TWO, KEY, ""),
        &[(NEW, record(2, "Accepted", ""))],
    );
    std::fs::hard_link(dir.join(NEW), dir.join(OLD)).unwrap();
    common::git(&dir, &["add", "-A"]);
    let (code, report) = apply(&dir, "ADR-1", "ADR-2");
    assert_eq!(
        (code, &report["status"]),
        (0, &"applied".into()),
        "{report}"
    );
    assert!(text(&dir, OLD).contains("Status: Superseded\nReplaced-by: ADR-2\n"));
    assert!(text(&dir, NEW).contains("Status: Accepted\nReplaces: ADR-1\n"));
    assert_clean(&dir, "hard-link");
}

/// A comment after a value stays; a header no line edit can keep whole is
/// refused before a byte is written.
#[test]
fn a_comment_is_kept_and_an_edit_the_record_would_not_read_back_is_refused() {
    let files = |fields: &str| {
        [
            (OLD, record(1, "Accepted", fields)),
            (NEW, record(2, "Accepted", "")),
            (THIRD, record(3, "Accepted", "Replaces: ADR-1\n")),
        ]
    };
    let dir = repo(
        "comment",
        &config(TWO, KEY, ""),
        &files("Replaced-by: ADR-3 # by hand\n"),
    );
    let (code, report) = apply(&dir, "ADR-1", "ADR-2");
    assert_eq!(code, 0, "{report}");
    assert!(text(&dir, OLD).contains("\nReplaced-by: ADR-3, ADR-2 # by hand\n"));

    for fields in ["\"Replaced-by\": ADR-3\n", "Replaced-by: >-\n  ADR-3\n"] {
        let dir = repo("refused", &config(TWO, KEY, ""), &files(fields));
        let before = all(&dir);
        let (code, report) = apply(&dir, "ADR-1", "ADR-2");
        assert_eq!(code, 2, "{report}");
        let error = report["error"].as_str().unwrap();
        assert!(
            error.contains("by hand") && error.contains("neither record is changed"),
            "{report}"
        );
        assert_eq!(all(&dir), before);
    }
}

/// The arguments alone say which record is old: neither the number nor the type
/// does, whichever of the two was filed first.
#[test]
fn a_lower_numbered_record_can_replace_a_higher_one() {
    for links in [ONE, TWO] {
        for (old, new, old_file, new_file) in [
            ("ADR-2", "ADR-1", NEW, OLD),
            ("ADR-2", "NOTE-1", NEW, NOTE),
            ("NOTE-1", "ADR-2", NOTE, NEW),
        ] {
            let dir = repo(
                "numbers",
                &config(links, KEY, ""),
                &[
                    (OLD, record(1, "Accepted", "")),
                    (NEW, record(2, "Accepted", "")),
                    (NOTE, record(1, "Accepted", "")),
                ],
            );
            let what = format!("{}: {old} with {new}", links.name);
            let (code, report) = apply(&dir, old, new);
            assert_eq!(code, 0, "{what}: {report}");
            assert!(
                text(&dir, old_file).contains("Status: Superseded\n"),
                "{what}"
            );
            assert!(
                text(&dir, old_file).contains(&format!("\n{}: {new}\n", links.inverse)),
                "{what}"
            );
            assert!(
                text(&dir, new_file).contains("Status: Accepted\n"),
                "{what}"
            );
            assert!(
                text(&dir, new_file).contains(&format!("\n{}: {old}\n", links.forward)),
                "{what}"
            );
            assert_clean(&dir, &what);
        }
    }
}

/// `adr` links with a pair and `note` with one two-way field: each record gets
/// the field, and the direction, its own type states.
#[test]
fn a_pair_on_one_side_and_a_two_way_field_on_the_other_are_each_written_as_declared() {
    let (types, note) = {
        let whole = config(TWO, KEY, "");
        let at = whole.find("  note:\n").unwrap();
        (
            whole[..at].to_string(),
            whole[at..].replace(TWO.fields, ONE.fields),
        )
    };
    let mixed = types + &note;
    for (old, new, old_file, new_file, old_link, new_link) in [
        (
            "ADR-1",
            "NOTE-1",
            OLD,
            NOTE,
            "Replaced-by: NOTE-1",
            "Swap: ADR-1",
        ),
        (
            "NOTE-1",
            "ADR-1",
            NOTE,
            OLD,
            "Swap: ADR-1",
            "Replaces: NOTE-1",
        ),
    ] {
        let dir = repo(
            "mixed",
            &mixed,
            &[
                (OLD, record(1, "Accepted", "")),
                (NOTE, record(1, "Accepted", "")),
            ],
        );
        let (code, report) = apply(&dir, old, new);
        assert_eq!(code, 0, "{old}: {report}");
        for (file, status, link) in [
            (old_file, "Superseded", old_link),
            (new_file, "Accepted", new_link),
        ] {
            assert!(
                text(&dir, file).starts_with(&format!("---\nStatus: {status}\n{link}\n---\n")),
                "{old}: {}",
                text(&dir, file)
            );
        }
        assert_clean(&dir, old);
        let once = all(&dir);
        assert_eq!(apply(&dir, old, new).1["status"], "ok", "{old}");
        assert_eq!(all(&dir), once);
    }
}

/// A shared pair where only `adr` declares the key: an `adr` moves, a `note`
/// cannot, and a proposed `note`'s link would be an error, so it waits.
#[test]
fn a_shared_pair_moves_only_the_type_that_declares_the_status() {
    let whole = config(TWO, KEY, "");
    let at = whole.find("  note:\n").unwrap();
    let half = whole[..at].to_string() + &whole[at..].replace(KEY, "");
    let files = |note: &str| {
        vec![
            (OLD, record(1, "Accepted", "")),
            (NOTE, record(1, note, "")),
        ]
    };
    let dir = repo("half-key", &half, &files("Accepted"));
    let (code, report) = apply(&dir, "ADR-1", "NOTE-1");
    assert_eq!(code, 0, "{report}");
    assert!(text(&dir, OLD).contains("Status: Superseded\nReplaced-by: NOTE-1\n"));
    assert!(text(&dir, NOTE).contains("Status: Accepted\nReplaces: ADR-1\n"));
    assert_clean(&dir, "half-key");

    for (note, old, new) in [
        ("Accepted", "NOTE-1", "ADR-1"),
        ("Proposed", "ADR-1", "NOTE-1"),
    ] {
        let dir = repo("half-key-refused", &half, &files(note));
        let before = all(&dir);
        let (code, report) = apply(&dir, old, new);
        assert_eq!(code, 2, "{old}: {report}");
        assert!(
            report["error"]
                .as_str()
                .unwrap()
                .contains("'note' declares no `statuses.superseded`"),
            "{old}: {report}"
        );
        assert_eq!(all(&dir), before, "{old}");
    }
}
