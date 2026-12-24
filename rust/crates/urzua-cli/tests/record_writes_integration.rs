//! What every command that writes into a record holds to: a header field is
//! written on its own header line or not at all, an unmerged record is not
//! written into, and a reason that is still a printed placeholder is refused.
//!
//! Verifies: SPEC-2, BUG-307, BUG-308, BUG-309, BUG-310

mod common;

use common::{commit_all, date_days_ago, git, TempDir};
use serde_json::Value;
use std::path::Path;

const MILE: &str = "docs/mile/MILE-1-a.md";
const OTHER: &str = "docs/mile/MILE-2-b.md";
const UNPINNED: &str = "docs/mile/MILE-3-c.md";
const OLD: &str = "docs/adr/ADR-1-old.md";
const NEW: &str = "docs/adr/ADR-2-new.md";
const FILES: [&str; 5] = [MILE, OTHER, UNPINNED, OLD, NEW];
const STALE: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const LOG: &str = "\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n";
const CONFIG: &str = "schema_version: 2
rules:
  status.delivery-agreement: error
  embodiment.claim-expired:
    level: warn
    anchor_field: Last-audited
    require_pin: [code]
    periods: [{type: mile, status: [Done], days: 30}]
  embodiment.back-pointer-resolution: {level: info, back_pointer_paths: [src]}
  claim.status-agreement: {level: error, claim_paths: [none], closed_statuses: [Done], trailers: [Closes]}
record_types:
  mile:
    dir: docs/mile
    required_fields: [Status]
    known_fields: [Realized-by, Last-audited, Stable-Id, Other]
    statuses:
      values: [Planned, \"It's planned\", Done]
      success: [Done]
      delivery: {delivered_tiers: [Implemented], unevidenced_tiers: [], not_done: [Planned, \"It's planned\"], set_status: Done}
  adr:
    dir: docs/adr
    required_fields: [Status]
    known_fields: [Swap]
    relation_fields: {supersession: Swap}
    statuses: {values: [Accepted, Superseded], success: [Accepted], failure: [Superseded], superseded: Superseded}
";

fn record(header: &str, body: &str) -> String {
    format!("---\n{header}\n---\n# T\n\n{body}\n{LOG}")
}

fn repo(files: &[(&str, String)]) -> TempDir {
    let dir = TempDir::new("urzua-record-writes");
    for d in ["docs/mile", "docs/adr", "src", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
        std::fs::write(dir.join(d).join(".gitkeep"), "").unwrap();
    }
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(dir.join("src/b.rs"), "fn b() {}\n").unwrap();
    for (path, text) in files {
        std::fs::write(dir.join(path), text).unwrap();
    }
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    commit_all(&dir, 40);
    dir
}

fn run(dir: &Path, args: &[&str]) -> (i32, Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let report = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {out:?}"));
    common::assert_next_action_agrees(&report);
    (out.status.code().unwrap(), report)
}

const BY: [&str; 5] = ["--apply", "--by", "ana", "--actor", "human"];

fn write(dir: &Path, args: &[&str]) -> (i32, Value) {
    run(dir, &[args, &BY].concat())
}

fn text(dir: &Path, path: &str) -> String {
    std::fs::read_to_string(dir.join(path)).unwrap()
}

/// Every command that writes into a record, as `(arguments, record)`.
fn writers() -> Vec<(Vec<&'static str>, &'static str)> {
    let reason = ["--reason", "read the cited file"];
    vec![
        (vec!["fix", "--ids", MILE], MILE),
        (
            [&["fix", "--rebaseline", "--ids", OTHER], &reason[..]].concat(),
            OTHER,
        ),
        (
            [&["fix", "--pin", "--ids", MILE], &reason[..]].concat(),
            MILE,
        ),
        (
            [
                &[
                    "fix",
                    "--pin",
                    "--ids",
                    OTHER,
                    "--replace",
                    "src/a.rs=src/b.rs",
                ],
                &reason[..],
            ]
            .concat(),
            OTHER,
        ),
        (
            [
                &["fix", "--pin", "--ids", OTHER, "--remove", "src/a.rs"],
                &reason[..],
            ]
            .concat(),
            OTHER,
        ),
        (
            [&["reverify", "--pin-only", "--ids", UNPINNED], &reason[..]].concat(),
            UNPINNED,
        ),
        (
            [&["supersede", "ADR-1", "--with", "ADR-2"], &reason[..]].concat(),
            OLD,
        ),
    ]
}

/// A repository every command of [`writers`] has something to write in.
fn all_pending(body: &str, comment: &str) -> TempDir {
    let pinned = format!("code:src/a.rs@sha256:{STALE}");
    repo(&[
        (
            MILE,
            record(
                &format!("Status: Planned{comment}\nRealized-by: code:src/a.rs{comment}"),
                body,
            ),
        ),
        (
            OTHER,
            record(
                &format!("Status: Done{comment}\nRealized-by: '{pinned}, code:src/b.rs'{comment}"),
                body,
            ),
        ),
        (
            UNPINNED,
            record(
                &format!("Status: Done{comment}\nRealized-by: code:src/b.rs{comment}"),
                body,
            ),
        ),
        (
            OLD,
            record(&format!("Status: Accepted{comment}\nSwap:{comment}"), body),
        ),
        (
            NEW,
            record(
                &format!("Status: Accepted{comment}\nSwap: ADR-9{comment}"),
                body,
            ),
        ),
    ])
}

/// The lines of `path`'s front matter.
fn header(dir: &Path, path: &str) -> Vec<String> {
    let text = text(dir, path);
    let header = text.split("---\n").nth(1).unwrap().to_string();
    header.lines().map(str::to_string).collect()
}

/// Verifies: BUG-307
#[test]
fn every_writer_keeps_a_comment_and_leaves_body_lines_that_look_like_fields() {
    let hash = urzua_io::sha256_hex_of_str;
    let (a, b) = (hash("fn a() {}\n"), hash("fn b() {}\n"));
    let body = "Status: Planned\n\nStatus: Accepted\n\nRealized-by: code:src/a.rs\n\nSwap: ADR-9";
    let wants = [
        vec![
            "Status: Done # c".to_string(),
            "Realized-by: code:src/a.rs # c".into(),
        ],
        vec![
            "Status: Done # c".into(),
            format!("Realized-by: 'code:src/a.rs@sha256:{a}, code:src/b.rs' # c"),
        ],
        vec![
            "Status: Planned # c".into(),
            format!("Realized-by: code:src/a.rs@sha256:{a} # c"),
        ],
        vec![
            "Status: Done # c".into(),
            format!("Realized-by: 'code:src/b.rs@sha256:{b}, code:src/b.rs' # c"),
        ],
        vec![
            "Status: Done # c".into(),
            "Realized-by: 'code:src/b.rs' # c".into(),
        ],
        vec![
            "Status: Done # c".into(),
            format!("Realized-by: code:src/b.rs@sha256:{b} # c"),
        ],
        vec!["Status: Superseded # c".into(), "Swap: ADR-2 # c".into()],
    ];
    for ((args, path), want) in writers().into_iter().zip(wants) {
        let dir = all_pending(body, " # c");
        let (code, report) = write(&dir, &args);
        assert_eq!(
            (code, &report["status"]),
            (0, &"applied".into()),
            "{args:?}: {report}"
        );
        assert_eq!(header(&dir, path), want, "{args:?}");
        assert!(
            text(&dir, path).contains(&format!("\n{body}\n")),
            "{args:?}"
        );
    }
}

/// Verifies: BUG-307
#[test]
fn a_status_repair_writes_the_header_or_nothing() {
    for (line, want) in [
        ("Status: Planned # c", Some("Status: Done # c")),
        ("Status: 'It''s planned'", Some("Status: 'Done'")),
        ("Status: \"It's planned\" # c", Some("Status: \"Done\" # c")),
        ("\"Status\": Planned", None),
        ("Status: >-\n  Planned", None),
        ("? Status\n: Planned", None),
    ] {
        let evidence = "Realized-by: code:src/a.rs";
        let body = "Status: Planned\n\nStatus: It's planned";
        let before = record(&format!("{line}\n{evidence}"), body);
        let dir = repo(&[(MILE, before.clone())]);
        let (code, report) = write(&dir, &["fix", "--ids", MILE]);
        let after = text(&dir, MILE);
        match want {
            Some(want) => {
                assert_eq!(
                    (code, &report["status"]),
                    (0, &"applied".into()),
                    "{report}"
                );
                assert_eq!(header(&dir, MILE), [want, evidence], "{line}");
                assert!(after.contains(&format!("\n{body}\n")), "{after}");
            }
            None => {
                assert_eq!(code, 1, "{line}: {report}");
                assert_eq!(report["repairs"], serde_json::json!([]), "{line}: {report}");
                assert_eq!(after, before, "{line}");
            }
        }
    }
}

/// Verifies: BUG-307
#[test]
fn a_prefix_lines_record_is_repaired_above_its_first_section() {
    let config = "schema_version: 2\nrules: {status.delivery-agreement: error}\nrecord_types:\n  mile:\n    dir: docs/mile\n    fields: {from: prefix-lines}\n    required_fields: [Status]\n    known_fields: [Realized-by]\n    revision_log: {required: false}\n    statuses:\n      values: ['Planned # c', Done]\n      success: [Done]\n      delivery: {delivered_tiers: [Implemented], unevidenced_tiers: [], not_done: ['Planned # c'], set_status: Done}\n";
    let text_of = |status: &str| {
        format!("# T\n\nStatus: {status}\nRealized-by: code:src/a.rs\n\n## Context\n\nStatus: Planned # c\n")
    };
    let dir = repo(&[
        (".urzua/config.yaml", config.into()),
        (MILE, text_of("Planned # c")),
    ]);
    let (code, report) = write(&dir, &["fix", "--ids", MILE]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(text(&dir, MILE), text_of("Done"));
}

/// Verifies: BUG-307
#[test]
fn a_renewal_dates_the_header_and_keeps_its_comment() {
    let pin = urzua_io::sha256_hex_of_str("fn a() {}\n");
    let header_of = |date: &str| {
        format!("Status: Done\nRealized-by: code:src/a.rs@sha256:{pin} # c\nLast-audited: {date} # by hand")
    };
    let dir = repo(&[(
        MILE,
        record(&header_of("2026-01-01"), "Last-audited: 2026-01-01"),
    )]);
    let (code, report) = write(
        &dir,
        &["reverify", "--ids", MILE, "--reason", "read the cited file"],
    );
    assert_eq!(code, 0, "{report}");
    let today = date_days_ago(0)[..10].to_string();
    assert_eq!(header(&dir, MILE).join("\n"), header_of(&today));
    assert!(text(&dir, MILE).contains("\nLast-audited: 2026-01-01\n"));
}

/// Verifies: BUG-307
#[test]
fn migrate_ids_refuses_a_header_an_inserted_line_would_break() {
    let flow = record("{Status: Done}", "b");
    let dir = repo(&[(MILE, flow.clone()), (OTHER, record("Status: Done", "b"))]);
    let (code, report) = run(&dir, &["migrate", "ids", "--apply"]);
    assert_eq!((code, &report["written"]), (1, &1.into()), "{report}");
    assert_eq!(text(&dir, MILE), flow);
    assert!(text(&dir, OTHER).starts_with("---\nStable-Id: "));
}

/// `path` merged from two branches that each change its last body line.
fn conflicted(path: &str) -> TempDir {
    let dir = all_pending("Line.", "");
    let clean = text(&dir, path);
    for side in ["x", "y"] {
        git(&dir, &["checkout", "-q", "-b", side, "main"]);
        std::fs::write(dir.join(path), clean.replace("Line.", side)).unwrap();
        commit_all(&dir, 38);
    }
    let merge = common::isolated_git()
        .args(["merge", "-q", "x"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(!merge.status.success() && text(&dir, path).contains("<<<<<<< "));
    dir
}

/// Verifies: BUG-309
#[test]
fn no_writer_writes_into_an_unmerged_record_and_each_names_fix_conflicts() {
    for (args, path) in writers() {
        let dir = conflicted(path);
        for staged in [false, true] {
            if staged {
                git(&dir, &["add", "-A"]);
            }
            let before = text(&dir, path);
            let pending: Vec<&str> = args
                .iter()
                .copied()
                .filter(|a| !["--reason", "read the cited file"].contains(a))
                .collect();
            for (_, report) in [write(&dir, &args), run(&dir, &pending)] {
                assert!(
                    report.to_string().contains("conflict markers"),
                    "{args:?}: {report}"
                );
                assert_ne!(report["status"], "applied", "{args:?}: {report}");
                assert_eq!(report["next_action"], "urzua fix --conflicts", "{args:?}");
            }
            assert_eq!(text(&dir, path), before, "{args:?}");
        }
    }
    let dir = conflicted(MILE);
    let before = text(&dir, MILE);
    let (code, report) = run(&dir, &["migrate", "ids", "--apply"]);
    assert_eq!(code, 1, "{report}");
    assert_eq!(text(&dir, MILE), before);
    let misnamed = "docs/mile/0007-old-name.md";
    std::fs::write(dir.join(misnamed), record("Status: Done", "b")).unwrap();
    let cites = before.replace("Line.", "") + "\nSee docs/mile/0007-old-name.md.\n";
    std::fs::write(dir.join(MILE), &cites).unwrap();
    git(&dir, &["add", misnamed]);
    let (code, report) = run(&dir, &["migrate", "filenames", "--apply"]);
    assert_eq!(code, 1, "{report}");
    assert!(report.to_string().contains("conflict markers"), "{report}");
    assert_eq!(text(&dir, MILE), cites);
    assert!(dir.join(misnamed).exists());
}

/// Verifies: BUG-309
#[test]
fn during_a_merge_the_other_records_are_still_written() {
    let dir = conflicted(MILE);
    let rebaseline = &writers()[1].0;
    let (code, report) = write(&dir, rebaseline);
    assert_eq!(
        (code, &report["status"]),
        (0, &"applied".into()),
        "{report}"
    );
    assert!(!text(&dir, OTHER).contains(&format!("@sha256:{STALE}")));
    let (_, report) = run(&dir, &["fix", "--conflicts"]);
    assert_eq!(report["conflicts"][0]["record"], MILE, "{report}");
}

/// Verifies: BUG-309
#[test]
fn conflict_markers_quoted_in_a_fenced_block_are_text() {
    let body = "```\n<<<<<<< ours\na\n=======\nb\n>>>>>>> theirs\n```";
    let dir = repo(&[(
        MILE,
        record("Status: Planned\nRealized-by: code:src/a.rs", body),
    )]);
    let (code, report) = write(&dir, &["fix", "--ids", MILE]);
    assert_eq!(code, 0, "{report}");
}

/// Every command that prints a word to replace, run as printed, is refused as a
/// usage error and writes nothing.
///
/// Verifies: BUG-308
#[test]
fn a_command_run_with_its_placeholder_left_in_is_refused() {
    let commit = |dir: &Path| {
        std::fs::write(dir.join("src/a.rs"), "fn a() { 1; }\n").unwrap();
        git(dir, &["commit", "-qam", "Change a\n\nCloses: MILE-1"]);
    };
    for listing in [
        &["fix", "--rebaseline"][..],
        &["fix", "--pin"],
        &["fix", "--from-commit", "HEAD"],
        &["reverify"],
        &["supersede", "ADR-1", "--with", "ADR-2"],
    ] {
        let dir = all_pending("Line.", "");
        if listing.contains(&"HEAD") {
            std::fs::write(dir.join(MILE), record("Status: Planned", "b")).unwrap();
            commit(&dir);
        }
        let (_, report) = run(&dir, listing);
        let argv: Vec<&str> = report["next_action_argv"]
            .as_array()
            .unwrap_or_else(|| panic!("{listing:?}: {report}"))
            .iter()
            .skip(1)
            .map(|w| w.as_str().unwrap())
            .collect();
        assert!(
            !report["next_action_inputs"].as_array().unwrap().is_empty(),
            "{report}"
        );
        let before: Vec<String> = FILES.map(|p| text(&dir, p)).to_vec();
        let (code, refused) = run(&dir, &argv);
        assert_eq!(
            (code, &refused["status"], &refused["error_kinds"]),
            (2, &"not-run".into(), &serde_json::json!(["usage"])),
            "{argv:?}: {refused}"
        );
        let placeholder = argv.last().unwrap();
        assert!(
            refused["error"].as_str().unwrap().contains(placeholder),
            "{refused}"
        );
        assert_eq!(FILES.map(|p| text(&dir, p)).to_vec(), before);
        let mut filled = argv.clone();
        *filled.last_mut().unwrap() = "a < b and <c> hold, as read";
        filled.extend(["--by", "ana"]);
        let (code, report) = run(&dir, &filled);
        assert_eq!(
            (code, &report["status"]),
            (0, &"applied".into()),
            "{filled:?}: {report}"
        );
    }
}

/// Verifies: BUG-308
#[test]
fn a_title_a_name_and_an_author_left_as_placeholders_are_refused() {
    let dir = repo(&[]);
    for args in [
        &["new", "mile", "<title>"][..],
        &["new", "mile", "A title", "--name", "<name>"],
        &["new", "mile", "A title", "--by", "<name>"],
        &["fix", "--apply", "--force", "--by", "<name>"],
        &["waive", "--from-report", "--by", "<name>"],
    ] {
        let (code, report) = run(&dir, args);
        assert_eq!(
            (code, &report["error_kinds"]),
            (2, &serde_json::json!(["usage"])),
            "{report}"
        );
        assert!(
            report["error"].as_str().unwrap().contains("placeholder"),
            "{report}"
        );
    }
    let (code, report) = run(
        &dir,
        &["new", "mile", "Compare <b> with <i>", "--by", "ana"],
    );
    assert_eq!(code, 0, "{report}");
}

/// Every placeholder a source file spells out after a free-text flag is one
/// the commands refuse.
///
/// Verifies: BUG-308
#[test]
fn every_placeholder_printed_after_a_free_text_flag_is_refused() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut pending = vec![crates.join("urzua-cli/src"), crates.join("urzua-core/src")];
    let (mut read, mut found) = (0, 0);
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            read += 1;
            let source: String = std::fs::read_to_string(&path)
                .unwrap_or_default()
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect();
            for flag in ["--reason ", "--by ", "--name "] {
                for after in source.split(flag).skip(1) {
                    let word = after.trim_start_matches(['\\', '"', '\'']);
                    let Some(end) = word.starts_with('<').then(|| word.find('>')).flatten() else {
                        continue;
                    };
                    let printed = &word[..=end];
                    assert!(
                        urzua_core::placeholders::is_printed(printed),
                        "{} prints `{flag}{printed}`: add it to placeholders.rs",
                        path.display()
                    );
                    found += 1;
                }
            }
        }
    }
    assert!(read > 100 && found > 0, "{read} files read, {found} found");
}

/// A status that cannot stand on one header line once made `fix` panic or write
/// a header nothing could read.
#[test]
fn a_status_with_a_line_break_or_a_control_character_is_refused_at_load() {
    let dir = repo(&[(
        MILE,
        record("Status: Planned\nRealized-by: code:src/a.rs", "b"),
    )]);
    let before = text(&dir, MILE);
    for value in [
        "Do\\nne",
        "Do\\tne",
        "Do\\u0085ne",
        "Do\\u2028ne",
        "\\u0007",
    ] {
        let status = format!("\"{value}\"");
        let mile = CONFIG
            .replace("planned\", Done]", &format!("planned\", {status}]"))
            .replacen("success: [Done]", &format!("success: [{status}]"), 1)
            .replace("set_status: Done", &format!("set_status: {status}"));
        let tier = format!(
            "{CONFIG}embodiment:\n  drift: Drifted\n  none: None\n  tiers: [{{state: {status}, evidence: code, claims_built: true}}]\n"
        );
        for config in [mile, tier] {
            std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
            let (code, report) = write(&dir, &["fix", "--ids", MILE]);
            assert_eq!(
                (code, &report["error_kinds"]),
                (2, &serde_json::json!(["config"])),
                "{report}"
            );
            assert!(
                report["error"]
                    .as_str()
                    .unwrap()
                    .contains("control character"),
                "{report}"
            );
            assert_eq!(text(&dir, MILE), before);
        }
    }
}

#[test]
fn a_moved_pin_leaves_the_rows_of_the_declared_log_and_moves_every_other_copy() {
    let pin = |file: &str, hash: &str| format!("code:src/{file}.rs@sha256:{hash}");
    let old = pin("a", STALE);
    let log = LOG.replace("**Revision log**", "**Changelog**");
    let text_of = format!(
        "---\nStatus: Done\nRealized-by: {old}\n---\n# T\n\nSee the **Revision log** elsewhere.\n\nCited as {old}.\n{log}> | 2026-01-02 | Pinned {old} first. | **structural** |\n\n## Later\n\nBelow the log, {old}.\n"
    );
    let dir = repo(&[(MILE, text_of)]);
    let declared = CONFIG.replace(
        "    dir: docs/mile\n",
        "    dir: docs/mile\n    revision_log: {marker: \"**Changelog**\"}\n",
    );
    std::fs::write(dir.join(".urzua/config.yaml"), declared).unwrap();
    let args = [
        "fix",
        "--pin",
        "--ids",
        MILE,
        "--replace",
        "src/a.rs=src/b.rs",
        "--reason",
        "read the cited file",
    ];
    let (code, report) = write(&dir, &args);
    assert_eq!(
        (code, &report["status"]),
        (0, &"applied".into()),
        "{report}"
    );
    let after = text(&dir, MILE);
    let moved = pin("b", &urzua_io::sha256_hex_of_str("fn b() {}\n"));
    assert!(after.contains(&format!("Realized-by: {moved}")), "{after}");
    assert!(after.contains(&format!("Cited as {moved}.")), "{after}");
    assert!(after.contains(&format!("Pinned {old} first.")), "{after}");
    assert!(
        after.contains(&format!("Below the log, {moved}.")),
        "{after}"
    );
}

#[test]
fn a_pin_is_removed_from_a_value_with_spaces_before_its_commas() {
    let pin = format!("code:src/a.rs@sha256:{STALE}");
    let value = format!("Status: Done\nRealized-by: code:src/b.rs , {pin} , test:src/a.rs");
    let dir = repo(&[(MILE, record(&value, "Body."))]);
    let args = [
        "fix",
        "--pin",
        "--ids",
        MILE,
        "--remove",
        "src/a.rs",
        "--reason",
        "read the cited file",
    ];
    let (code, report) = write(&dir, &args);
    assert_eq!(
        (code, &report["status"]),
        (0, &"applied".into()),
        "{report}"
    );
    let line = &header(&dir, MILE)[1];
    assert!(
        !line.contains(&pin) && line.contains("test:src/a.rs"),
        "{line}"
    );
}

#[test]
fn a_pin_cited_twice_and_nothing_else_is_not_removed() {
    let pin = format!("code:src/a.rs@sha256:{STALE}");
    let text_of = record(&format!("Status: Done\nRealized-by: {pin}, {pin}"), "Body.");
    let dir = repo(&[(MILE, text_of.clone())]);
    let args = [
        "fix",
        "--pin",
        "--ids",
        MILE,
        "--remove",
        "src/a.rs",
        "--reason",
        "read the cited file",
    ];
    let (code, report) = write(&dir, &args);
    assert_ne!(
        (code, &report["status"]),
        (0, &"applied".into()),
        "{report}"
    );
    assert_eq!(text(&dir, MILE), text_of);
}

#[test]
fn a_pin_another_field_also_states_is_removed_from_the_evidence_alone() {
    let pin = format!("code:src/a.rs@sha256:{STALE}");
    for other in [pin.clone(), format!("test:src/a.rs, {pin}")] {
        let value = format!("Status: Done\nOther: {other}\nRealized-by: code:src/b.rs, {pin}");
        let dir = repo(&[(MILE, record(&value, "Body."))]);
        let args = [
            "fix",
            "--pin",
            "--ids",
            MILE,
            "--remove",
            "src/a.rs",
            "--reason",
            "read the cited file",
        ];
        let (code, report) = write(&dir, &args);
        assert_eq!(
            (code, &report["status"]),
            (0, &"applied".into()),
            "{report}"
        );
        let header = header(&dir, MILE);
        assert_eq!(header[1], format!("Other: {other}"));
        assert_eq!(header[2], "Realized-by: code:src/b.rs");
    }
}
