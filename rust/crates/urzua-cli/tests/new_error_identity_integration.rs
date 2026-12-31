//! BUG-331: which errors of an edit are new. The edit hook, `judge` and the
//! report after a command compare an error with the copy before the edit by what
//! it is about, and count equal ones.

mod common;

use std::path::Path;

use serde_json::{json, Value};

const RECORD: &str = "docs/adr/ADR-1-a.md";
const CONFIG: &str = r#"schema_version: 2
record_types:
  adr:
    dir: docs/adr
    required_fields: [Status]
    known_fields: [Tag, Note, tag]
    statuses:
      values: [Proposed, Accepted]
    field_formats:
      Tag: {pattern: '^[a-z]+$'}
      Note: {max_length: 70, whole_value: true}
    revision_log:
      class_column: Class
      date_column: Date
    sections:
      from: headings
      unique_headings: true
rules:
  status.undeclared-value: error
  filename.title-consistency: error
  field.value-format: error
  header.case-variant-key: error
  citation.resolution: error
  citation.path-exists: {level: error, reference_sections: [References]}
  revision-log.change-class-required: error
  section.duplicate: error
harness:
  adapters: [claude-code]
  guardrails:
    editor-hook: {enabled: true}
    post-command: {enabled: true}
"#;

fn repo(config: &str, on_disk: &str) -> common::TempDir {
    let dir = common::TempDir::new("urzua-new-error");
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    std::fs::write(dir.join(".gitignore"), ".urzua/cache/\n").unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    std::fs::write(dir.join(RECORD), on_disk).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn urzua(dir: &Path, args: &[&str], input: &str) -> Value {
    let mut child = common::urzua()
        .args(args)
        .current_dir(dir)
        .env_remove("URZUA_HOOK_OVERRIDE")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    common::write_stdin(&mut child, input);
    let out = child.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"))
}

fn edit(dir: &Path, content: &str) -> Value {
    let request = json!({
        "event": "edit", "tool": "Write", "actor": "agent", "cwd": dir,
        "paths": [RECORD], "content": content,
    });
    urzua(dir, &["harness", "run", "edit"], &request.to_string())
}

fn b64(bytes: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .flat_map(|c| {
            let n = (0..3).fold(0, |n, i| (n << 8) | u32::from(*c.get(i).unwrap_or(&0)));
            (0..4).map(move |i| match i <= c.len() {
                true => A[((n >> (18 - 6 * i)) & 63) as usize] as char,
                false => '=',
            })
        })
        .collect()
}

fn judge(dir: &Path, content: &str) -> Value {
    let query = json!({
        "schema": 1, "query": "judge", "base": null, "person": null,
        "paths": [{"path": RECORD, "content": b64(content.as_bytes())}],
    });
    urzua(dir, &["judge"], &query.to_string())["harness_verdict"].clone()
}

/// The new and the standing findings of the report after a command that wrote
/// `content`; the file is put back.
fn after_command(dir: &Path, on_disk: &str, content: &str) -> (usize, usize) {
    std::fs::write(dir.join(RECORD), content).unwrap();
    let out = urzua(dir, &["harness", "run", "post-command"], "{}");
    std::fs::write(dir.join(RECORD), on_disk).unwrap();
    let count = |key: &str| out[key].as_array().map_or(0, Vec::len);
    (count("findings"), count("pre_existing"))
}

fn record(header: &str, title: &str, body: &str) -> String {
    format!("---\nStatus: Proposed\n{header}---\n# {title}\n\nprose\n{body}")
}

fn tag(value: &str) -> String {
    record(&format!("Tag: {value}\n"), "ADR-1: T", "")
}

fn references(paths: &[&str]) -> String {
    let list: String = paths.iter().map(|p| format!("- `{p}`\n")).collect();
    record("", "ADR-1: T", &format!("\n## References\n\n{list}"))
}

fn log(rows: &str) -> String {
    let body =
        format!("\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n{rows}");
    record("", "ADR-1: T", &body)
}

/// `new` errors of the edit from `on_disk` to `proposed`, by all three ways.
fn assert_new(what: &str, on_disk: &str, proposed: &str, new: usize) {
    let dir = repo(CONFIG, on_disk);
    for (way, verdict) in [
        ("edit", edit(&dir, proposed)),
        ("judge", judge(&dir, proposed)),
    ] {
        let refused = verdict["verdict"] == "block";
        assert_eq!(refused, new > 0, "{what}, {way}: {verdict}");
        if refused {
            let found = verdict["findings"].as_array().unwrap().len();
            assert_eq!(found, new, "{what}, {way}: {verdict}");
        }
    }
    let (found, _) = after_command(&dir, on_disk, proposed);
    assert_eq!(found, new, "{what}, post-command");
}

#[test]
fn a_value_that_differs_after_its_sixtieth_character_is_a_new_error() {
    let long = |end: &str| format!("{}{end}", "X".repeat(60));
    let (a, b) = (long("a"), long("b"));
    assert_new("format", &tag(&a), &tag(&b), 1);
    let note = |v: &str| {
        record(
            &format!("Note: {}{v}\n", "word ".repeat(14)),
            "ADR-1: T",
            "",
        )
    };
    assert_new("length", &note("a"), &note("b"), 1);

    let words = |end: &str| format!("{} {end}", "word ".repeat(12).trim_end());
    for (what, before, after) in [
        (
            "no id",
            format!("Notes {}", words("a")),
            format!("Notes {}", words("b")),
        ),
        (
            "mismatch",
            format!("ADR-2 {}", words("a")),
            format!("ADR-2 {}", words("b")),
        ),
        (
            "overflow",
            format!("ADR-99999999999999999999999 {}", words("a")),
            format!("ADR-99999999999999999999999 {}", words("b")),
        ),
    ] {
        let (before, after) = (record("", &before, ""), record("", &after, ""));
        assert_new(what, &before, &after, 1);
        assert_new(what, &before, &format!("{before}\nmore\n"), 0);
    }
    assert_new("same value", &tag(&a), &format!("{}\nmore\n", tag(&a)), 0);
}

#[test]
fn a_title_that_breaks_a_declared_form_after_its_sixtieth_character_is_a_new_error() {
    let config = CONFIG.replacen(
        "    sections:\n",
        "    identity: {from: filename, pattern: '^(?P<prefix>ADR)-(?P<number>\\d+)-(?P<slug>.+)$'}\n    sections:\n",
        1,
    );
    let title = |end: &str| record("", &format!("{}{end} T", "x".repeat(60)), "");
    let dir = repo(&config, &title("a"));
    let refused = edit(&dir, &title("b"));
    assert_eq!(refused["verdict"], "block", "{refused}");
    assert!(refused["message"]
        .as_str()
        .unwrap()
        .contains("declares its title form"));
    let kept = edit(&dir, &title("a T").replace("a T T", "a T, reworded"));
    assert_ne!(kept["verdict"], "block", "{kept}");
}

#[test]
fn a_second_equal_error_is_new_and_the_added_one_is_named() {
    let one = references(&["docs/gone.md"]);
    assert_new(
        "path",
        &one,
        &references(&["docs/gone.md", "docs/gone.md"]),
        1,
    );
    let cite = |n: usize| record("", "ADR-1: T", &"\nSee ADR-99.\n".repeat(n));
    assert_new("id", &cite(1), &cite(3), 2);

    let base = record("", "ADR-1: T", "\nSee ADR-99.\n");
    let first = base.replacen("prose\n", "prose ADR-99\n", 1);
    let dir = repo(CONFIG, &base);
    let verdict = edit(&dir, &first);
    assert_eq!(verdict["findings"][0]["line"], 6, "{verdict}");
}

#[test]
fn an_edit_that_fixes_or_moves_an_old_error_is_let_through() {
    let two = references(&["docs/gone.md", "docs/gone.md"]);
    let one = references(&["docs/gone.md"]);
    assert_new("one of two fixed", &two, &one, 0);
    assert_new(
        "moved",
        &one,
        &one.replacen("prose\n", "more\n\nprose\n", 1),
        0,
    );
    assert_new(
        "one of two values fixed",
        &tag("BAD, BAD, good"),
        &tag("BAD, fine, good"),
        0,
    );
    assert_new("a second value", &tag("BAD, good"), &tag("BAD, BAD"), 1);
}

#[test]
fn an_old_error_whose_message_names_a_line_is_not_new_on_another_line() {
    let twice = record("", "ADR-1: T", "\n## A\n\nx\n\n## A\n\ny\n");
    let wide = log("> | 2026-01-01 | a | b | c | **structural** |\n");
    let keys = record("Tag: a\ntag: b\n", "ADR-1: T", "");
    for (what, on_disk, moved) in [
        (
            "heading",
            &twice,
            twice.replacen("prose\n", "more\n\nprose\n", 1),
        ),
        ("row", &wide, wide.replacen("prose\n", "more\n\nprose\n", 1)),
        (
            "keys",
            &keys,
            keys.replacen("Tag: a\n", "Note: n\nTag: a\n", 1),
        ),
    ] {
        assert_new(what, on_disk, &moved, 0);
        let dir = repo(CONFIG, on_disk);
        let (_, standing) = after_command(&dir, on_disk, &moved);
        assert!(standing > 0, "{what}: the error is still there");
    }
    let thrice = format!("{twice}\n## A\n\nz\n");
    assert_new("a third heading", &twice, &thrice, 1);
}

#[test]
fn an_old_error_of_a_checklist_item_is_not_new_when_an_item_is_added_above_it() {
    let config = r#"schema_version: 2
embodiment:
  drift: Drift detected
  tiers:
    - {state: Verified, evidence: test, claims_built: true}
    - {state: Implemented, evidence: code, claims_built: true}
  none: Not started
record_types:
  adr:
    dir: docs/adr
    required_fields: [Status]
    known_fields: [Realized-by]
    statuses:
      values: [Open, InProgress, Done]
      success: [Done]
      delivery:
        delivered_tiers: [Implemented]
        unevidenced_tiers: []
        not_done: [Open, InProgress]
        set_status: Done
        items:
          section: Acceptance
          clause_separator: " — "
          evidence_marker: "evidence:"
          waiver_marker: "waived:"
          partial_status: InProgress
    sections: {from: headings, depth: 2, required: [{name: Acceptance}]}
    companion_fields:
      - [embodiment_state, embodiment_locator]
rules:
  embodiment.locator-exists: error
  status.done-items-shape: error
harness:
  adapters: [claude-code]
  guardrails:
    editor-hook: {enabled: true}
"#;
    let items =
        |list: &str| format!("---\nStatus: Open\n---\n# ADR-1: T\n\n## Acceptance\n\n{list}");
    for (rule, bad) in [
        (
            "embodiment.locator-exists",
            "- a — evidence: code:gone.rs\n",
        ),
        ("status.done-items-shape", "- b — waived: nothing\n"),
    ] {
        let dir = repo(config, &items(bad));
        let moved = edit(&dir, &items(&format!("- c\n{bad}")));
        assert_ne!(moved["verdict"], "block", "{moved}");
        let old = moved["message"].as_str().unwrap();
        assert!(old.contains(rule), "the error is still there: {moved}");
        let second = edit(&dir, &items(&format!("{bad}{bad}")));
        assert_eq!(second["verdict"], "block", "{second}");
        assert_eq!(second["findings"][0]["rule"], rule, "{second}");
    }
}

#[test]
fn a_further_change_to_a_decided_body_is_new_and_a_moved_one_is_not() {
    let config = CONFIG.replacen(
        "rules:\n",
        "rules:\n  section.decided-body-changed: {level: error, decision_types: {adr: [Accepted]}, appendable_sections: ['^Amendment']}\n",
        1,
    );
    let row =
        "> | 2026-01-01 | first | **structural** |\n> | 2026-01-02 | second | **structural** |\n";
    let decided = log(row).replacen("Proposed", "Accepted", 1).replacen(
        "prose\n",
        "prose\n\n## A\n\none\n\n## B\n\ntwo\n",
        1,
    );
    let changed = decided.replacen("one", "ONE", 1);
    let row_changed = decided.replacen("first", "other", 1);
    let refused = |on_disk: &str, proposed: &str| {
        let dir = repo(&config, &decided);
        std::fs::write(dir.join(RECORD), on_disk).unwrap();
        let verdict = edit(&dir, proposed);
        let listed = verdict["message"].as_str().unwrap();
        assert!(listed.contains("section.decided-body-changed"), "{verdict}");
        verdict["verdict"] == "block"
    };
    assert!(refused(&decided, &changed));
    assert!(refused(&changed, &changed.replacen("two", "TWO", 1)));
    assert!(refused(
        &row_changed,
        &row_changed.replacen("other", "third", 1)
    ));
    let moved = changed.replacen("Status: Accepted\n", "Status: Accepted\nTag: a\n", 1);
    assert!(!refused(&changed, &moved));
    let both = changed.replacen("two", "TWO", 1);
    assert!(!refused(&both, &both.replacen("ONE", "one", 1)));

    let long = changed.replacen("two", "TWO and MORE", 1);
    assert!(refused(&both, &long));
    assert!(!refused(&long, &long.replacen("TWO", "two", 1)));
    let no_rows = decided[..decided.find("> | 2026-01-01").unwrap()].to_string();
    let no_rows = no_rows.replacen("one", "ONE", 1);
    let one_row = format!("{no_rows}> | 2026-01-01 | first | **structural** |\n");
    assert!(!refused(&no_rows, &one_row));
    assert!(refused(&one_row, &no_rows));
}

#[test]
fn block_on_all_still_refuses_an_old_error() {
    let config = CONFIG.replacen(
        "schema_version: 2\n",
        "schema_version: 2\nblock_on: all\n",
        1,
    );
    let on_disk = references(&["docs/gone.md", "docs/gone.md"]);
    let dir = repo(&config, &on_disk);
    let verdict = edit(&dir, &references(&["docs/gone.md"]));
    assert_eq!(verdict["verdict"], "block", "{verdict}");
    assert_eq!(verdict["findings"].as_array().unwrap().len(), 1);
}

#[test]
fn what_an_error_is_known_by_is_in_no_output() {
    let long = tag(&"X".repeat(61));
    let dir = repo(CONFIG, &record("", "ADR-1: T", ""));
    let check = urzua(&dir, &["check", "--stdin-path", RECORD], &long);
    for finding in [&check["findings"][0], &judge(&dir, &long)["findings"][0]] {
        assert_eq!(finding["rule"], "field.value-format", "{finding}");
        assert!(finding.get("identity").is_none(), "{finding}");
        let message = finding["message"].as_str().unwrap();
        assert!(message.contains(&format!("'{}...'", "X".repeat(60))));
    }
}
