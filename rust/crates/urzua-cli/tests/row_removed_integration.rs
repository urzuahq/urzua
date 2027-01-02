//! MILE-313: under `check --base`, every revision-log row a record had at the
//! merge base is still in its log.

mod common;

use std::path::Path;

use common::git;

const RULE: &str = "revision-log.row-removed";
const REC: &str = "notes/NOTE-1-x.md";
const SID: &str = "01M7K8KEH2X3S1MCMZN0ZMR1W4";

const FIRST: &str = "2026-11-01 | Filed. | **structural**";
const SECOND: &str = "2026-11-02 | The branch's own row. | **substantive**";
const MAINS: &str = "2026-11-03 | The row main gained. | **structural**";

/// A type no built-in knows, so nothing can rest on a name.
fn config(rules: &str, log: &str) -> String {
    format!(
        "schema_version: 2\nrules: {{{rules}}}\nrecord_types:\n  note:\n    dir: notes\n    prefix: NOTE\n    required_fields: [State]\n    known_fields: [Stable-Id]\n    header_shape: yaml-frontmatter\n    revision_log: {log}\n"
    )
}

const LOG: &str = "{marker: '**Revision log**'}";
const ON: &str = "field.quality: error";

fn note_with(opening: &str, header: &str, rows: &[&str]) -> String {
    let rule = "---|".repeat(header.split(" | ").count());
    let mut s = format!(
        "---\nState: Open\nStable-Id: {SID}\n---\n# X\n\nText.\n\n> {opening}\n>\n> | {header} |\n> |{rule}\n"
    );
    for r in rows {
        s.push_str(&format!("> | {r} |\n"));
    }
    s
}

fn note(rows: &[&str]) -> String {
    note_with("**Revision log**", "Date | Change | Class", rows)
}

fn write(dir: &Path, path: &str, text: impl AsRef<[u8]>) {
    let path = dir.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
}

/// A repository whose `main` holds the record with `rows`, left on `side`.
fn fixture_with(name: &str, config: &str, record: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-row-removed-{name}"));
    std::fs::create_dir_all(&*dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    write(&dir, ".urzua/config.yaml", config);
    write(&dir, REC, record);
    commit(&dir, "base");
    git(&dir, &["checkout", "-q", "-b", "side"]);
    dir
}

fn fixture(name: &str, rows: &[&str]) -> common::TempDir {
    fixture_with(name, &config(ON, LOG), &note(rows))
}

fn check(dir: &Path, base: &str) -> (Option<i32>, serde_json::Value) {
    let out = common::urzua()
        .args(["check", "--base", base])
        .current_dir(dir)
        .output()
        .unwrap();
    let report = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    (out.status.code(), report)
}

fn found(report: &serde_json::Value) -> Vec<(String, String)> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == RULE && f["waived"].is_null())
        .map(|f| {
            let text = |k: &str| f[k].as_str().unwrap_or_default().to_string();
            (text("file"), text("message"))
        })
        .collect()
}

fn removed(dir: &Path) -> Vec<String> {
    found(&check(dir, "main").1)
        .into_iter()
        .map(|(_, message)| message)
        .collect()
}

fn execution(report: &serde_json::Value) -> serde_json::Value {
    report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .unwrap_or_else(|| panic!("{RULE} is not listed: {report}"))
        .clone()
}

/// Both sides add a row, and the conflict is resolved by keeping the branch's.
fn merged_keeping_one_side(name: &str) -> common::TempDir {
    let dir = fixture(name, &[FIRST]);
    write(&dir, REC, note(&[FIRST, SECOND]));
    commit(&dir, "the branch's row");
    git(&dir, &["checkout", "-q", "main"]);
    write(&dir, REC, note(&[FIRST, MAINS]));
    commit(&dir, "main's row");
    git(&dir, &["checkout", "-q", "side"]);
    let merge = common::isolated_git()
        .args(["merge", "-q", "main"])
        .current_dir(&*dir)
        .output()
        .unwrap();
    assert!(!merge.status.success(), "the two rows conflict");
    dir
}

#[test]
fn a_merge_that_keeps_one_side_reports_the_row_it_dropped() {
    let dir = merged_keeping_one_side("merge");
    write(&dir, REC, note(&[FIRST, SECOND]));
    git(&dir, &["add", "-A"]);
    // Pending, the record is as the branch's last commit has it.
    for base in ["MERGE_HEAD", "main"] {
        let (code, report) = check(&dir, base);
        let found = found(&report);
        assert_eq!(found.len(), 1, "{base}: {report}");
        assert_eq!(found[0].0, REC);
        for cell in [
            "Date: \"2026-11-03\"",
            "Change: \"The row main gained.\"",
            "Class: \"structural\"",
        ] {
            assert!(found[0].1.contains(cell), "{base} {cell}: {found:?}");
        }
        assert_eq!(code, Some(1), "{base}: {report}");
        if base == "MERGE_HEAD" {
            commit(&dir, "merge");
        }
    }
    write(&dir, REC, note(&[FIRST, MAINS, SECOND]));
    let (code, report) = check(&dir, "main");
    assert_eq!((code, found(&report).len()), (Some(0), 0), "{report}");
}

#[test]
fn a_row_main_gained_that_the_branch_has_not_merged_is_not_reported() {
    let dir = fixture("unmerged", &[FIRST]);
    write(&dir, REC, note(&[FIRST, SECOND]));
    commit(&dir, "the branch's row");
    git(&dir, &["checkout", "-q", "main"]);
    write(&dir, REC, note(&[FIRST, MAINS]));
    commit(&dir, "main's row");
    git(&dir, &["checkout", "-q", "side"]);
    assert_eq!(removed(&dir), Vec::<String>::new());
}

#[test]
fn a_renamed_record_is_matched_by_its_identity() {
    // The text is rewritten, so git detects no rename and only the id pairs.
    let dir = fixture("renamed", &[FIRST, SECOND]);
    git(&dir, &["rm", "-q", REC]);
    let other =
        "Another text, long enough that nothing of the old file is recognised.\n".repeat(20);
    let text = note(&[FIRST]).replace("Text.\n", &other);
    write(&dir, "notes/NOTE-1-renamed.md", &text);
    commit(&dir, "rename");
    let (_, report) = check(&dir, "main");
    let hits = found(&report);
    assert_eq!(hits.len(), 1, "{report}");
    assert_eq!(hits[0].0, "notes/NOTE-1-renamed.md");
    assert!(hits[0].1.contains("The branch's own row."), "{hits:?}");
}

#[test]
fn a_record_deleted_and_created_again_under_another_number_is_matched_by_its_stable_id() {
    let dir = fixture("recreated", &[FIRST, SECOND]);
    git(&dir, &["rm", "-q", REC]);
    commit(&dir, "delete");
    let other =
        "Another text, long enough that nothing of the old file is recognised.\n".repeat(20);
    let text = note(&["2026-11-09 | Tool-authored. | **structural**"]).replace("Text.\n", &other);
    write(&dir, "notes/NOTE-7-again.md", &text);
    commit(&dir, "create again");
    let (_, report) = check(&dir, "main");
    let hits = found(&report);
    assert_eq!(hits.len(), 2, "{report}");
    assert!(hits.iter().all(|h| h.0 == "notes/NOTE-7-again.md"));
    // Another record that takes neither its id nor its Stable-Id is new.
    let stranger = text.replace(SID, "01M9AYGKEZBKHSTFF35PJSEE77");
    write(&dir, "notes/NOTE-7-again.md", stranger);
    commit(&dir, "a stranger");
    assert_eq!(removed(&dir), Vec::<String>::new());
}

#[test]
fn a_log_removed_whole_is_one_finding() {
    let dir = fixture("whole", &[FIRST, SECOND, MAINS]);
    let text = note(&[]);
    let cut = text.find("> **Revision log**").unwrap();
    for now in [&text[..cut], &text] {
        write(&dir, REC, now);
        let found = removed(&dir);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("had 3 rows"), "{found:?}");
    }
}

#[test]
fn an_edited_row_and_a_lost_copy_are_reported_and_layout_is_not() {
    let odd = "2026-11-05 | One \\| two *three* a_b. | structural";
    let dir = fixture("edits", &[FIRST, SECOND, SECOND, odd]);
    let relaid = [
        "2026-11-05   |  One \\|  two *three* a\\_b. | **structural**",
        SECOND,
        FIRST,
        SECOND,
    ];
    write(&dir, REC, note(&relaid));
    assert_eq!(removed(&dir), Vec::<String>::new(), "moved and re-padded");

    write(&dir, REC, note(&[FIRST, SECOND, odd]));
    let found = removed(&dir);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("fewer times"), "{found:?}");

    let reworded = SECOND.replace("own row", "other row");
    write(&dir, REC, note(&[FIRST, SECOND, &reworded, odd]));
    assert_eq!(removed(&dir).len(), 1, "a reworded row");
}

#[test]
fn the_edits_other_rules_ask_for_are_not_removals() {
    let stray = "2026-11-02 | Runs a | b. | **structural**";
    let unclassed = "2026-11-03 | No class. | -";
    let linked = "2026-11-04 | See [it](NOTE-2-old.md). | **structural**";
    let dir = fixture("repairs", &[FIRST, stray, unclassed, linked]);
    git(&dir, &["checkout", "-q", "main"]);
    let second = note(&[FIRST]).replace(SID, "01M9AYGKEZBKHSTFF35PJSEE77");
    write(&dir, "notes/NOTE-2-old.md", second);
    commit(&dir, "another");
    git(&dir, &["checkout", "-q", "side"]);
    git(&dir, &["merge", "-q", "main"]);
    git(&dir, &["mv", "notes/NOTE-2-old.md", "notes/NOTE-2-new.md"]);
    let escaped = stray.replace("a | b", "a \\| b");
    let classed = unclassed.replace("| -", "| **structural**");
    let relinked = linked.replace("-old", "-new");
    write(&dir, REC, note(&[FIRST, &escaped, &classed, &relinked]));
    git(&dir, &["add", "-A"]);
    assert_eq!(removed(&dir), Vec::<String>::new());

    let reclassed = FIRST.replace("structural", "cosmetic");
    write(
        &dir,
        REC,
        note(&[&reclassed, &escaped, &classed, &relinked]),
    );
    assert_eq!(removed(&dir).len(), 1, "an accepted class is not repaired");
}

#[test]
fn a_log_declared_otherwise_since_the_base_is_compared_by_its_columns() {
    let dir = fixture("redeclared", &[FIRST, SECOND]);
    let log = "{heading: History, class_column: Kind, date_column: Date}";
    write(&dir, ".urzua/config.yaml", config(ON, log));
    let header = "Date | Author | Change | Kind";
    let rows = [
        "2026-11-01 | ana | Filed. | **structural**",
        "2026-11-02 | ana | The branch's own row. | **substantive**",
    ];
    let text = |rows: &[&str]| note_with("## History", header, rows).replace("> ", "");
    write(&dir, REC, text(&rows));
    assert_eq!(removed(&dir), Vec::<String>::new());
    write(&dir, REC, text(&rows[..1]));
    let found = removed(&dir);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("2026-11-02"), "{found:?}");
}

#[test]
fn a_base_copy_that_cannot_be_read_is_said_and_counted() {
    let dir = fixture("unreadable", &[FIRST]);
    git(&dir, &["checkout", "-q", "main"]);
    let mut bytes = note(&[FIRST, SECOND]).into_bytes();
    bytes.extend([0xff, 0xfe, b'\n']);
    write(&dir, REC, bytes);
    commit(&dir, "not UTF-8");
    git(&dir, &["checkout", "-q", "-B", "side"]);
    write(&dir, REC, note(&[FIRST]));
    let (_, report) = check(&dir, "main");
    let notices = report["notices"].as_array().unwrap();
    assert!(
        notices
            .iter()
            .any(|n| n["subject"] == RULE && n["message"].as_str().unwrap().contains(REC)),
        "{report}"
    );
    let population = &execution(&report)["population"];
    assert_eq!(population["unreadable"], 1, "{report}");
}

#[test]
fn a_waiver_excuses_it_and_a_deleted_record_is_not_judged() {
    let waivers = "  waiver:\n    dir: waivers\n    prefix: WAIVER\n    required_fields: [Rule, Scope, Reason, Expires]\n    header_shape: yaml-frontmatter\n";
    let config = config(ON, LOG) + waivers;
    let dir = fixture_with("waived", &config, &note(&[FIRST, SECOND]));
    write(&dir, REC, note(&[FIRST]));
    assert_eq!(removed(&dir).len(), 1);
    write(
        &dir,
        "waivers/WAIVER-1-row.md",
        format!("---\nRule: {RULE}\nScope: {REC}\nReason: The row named a person by mistake.\nExpires: 2099-01-01\n---\n# W\n"),
    );
    git(&dir, &["add", "-A"]);
    let (code, report) = check(&dir, "main");
    assert_eq!((code, found(&report).len()), (Some(0), 0), "{report}");
    assert!(report.to_string().contains(RULE), "{report}");

    git(&dir, &["rm", "-qf", REC, "waivers/WAIVER-1-row.md"]);
    assert_eq!(removed(&dir), Vec::<String>::new());
}

#[test]
fn a_change_that_turns_the_rule_off_is_still_judged() {
    let dir = fixture("off", &[FIRST, SECOND]);
    write(
        &dir,
        ".urzua/config.yaml",
        config(&format!("{ON}, {RULE}: off"), LOG),
    );
    write(&dir, REC, note(&[FIRST]));
    assert_eq!(removed(&dir).len(), 1);
    commit(&dir, "off");
    git(&dir, &["branch", "-f", "main"]);
    write(&dir, REC, note(&[]));
    assert_eq!(removed(&dir), Vec::<String>::new());
}

#[test]
fn a_row_the_branch_wrote_may_be_corrected_against_its_own_last_commit() {
    let dir = fixture("own", &[FIRST]);
    write(&dir, REC, note(&[FIRST, SECOND]));
    commit(&dir, "the branch's row");
    write(
        &dir,
        REC,
        note(&[FIRST, &SECOND.replace("own row", "corrected row")]),
    );
    let (code, report) = check(&dir, "HEAD");
    assert_eq!((code, found(&report).len()), (Some(0), 0), "{report}");
    assert_eq!(execution(&report)["status"], "not-applicable", "{report}");
    assert_eq!(removed(&dir), Vec::<String>::new());
    assert_eq!(execution(&check(&dir, "main").1)["status"], "ran");
}
