//! A gate on a type that declares no statuses is refused with the key to add
//! and the values the records use (`MILE-442`, `SPEC-3`).
//!
//! Verifies: SPEC-3

mod common;

use std::path::Path;

fn refusal(label: &str, statuses: &str, records: &[(&str, &str)]) -> String {
    let dir = common::TempDir::new(&format!("urzua-gate-statuses-{label}"));
    common::git(&dir, &["init", "-q"]);
    let config = format!(
        "schema_version: 2\nrecord_types:\n  decision:\n    dir: docs/decisions\n    header_shape: yaml-frontmatter\n{statuses}rules:\n  diff.decider-required: error\nauthority:\n  decider_table: base\n  deciders: {{leads: {{logins: [ana]}}}}\n  gates:\n    - {{type: decision, to: [Agreed], by: leads}}\n"
    );
    write(dir.path(), ".urzua/config.yaml", &config);
    for (name, status) in records {
        let text = format!("---\n{status}\n---\n# T\n");
        write(dir.path(), &format!("docs/decisions/{name}"), &text);
    }
    let out = common::urzua()
        .arg("check")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(out.stderr.is_empty());
    assert_eq!(out.status.code(), Some(2));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["error_kinds"], serde_json::json!(["config"]));
    report["error"].as_str().unwrap().to_string()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn the_refusal_names_the_key_and_the_values_the_records_use() {
    let records = [
        ("DECISION-1-a.md", "Status: Agreed"),
        ("DECISION-2-b.md", "Status: Open"),
        ("DECISION-3-c.md", "Status: Agreed"),
        ("DECISION-4-d.md", "Date: 2026-01-01"),
    ];
    for (label, statuses) in [
        ("absent", ""),
        ("pending-only", "    statuses: {pending: [Later]}\n"),
    ] {
        let error = refusal(label, statuses, &records);
        assert!(
            error.contains("record_types.decision.statuses.values"),
            "{error}"
        );
        assert!(error.contains("'Agreed' (2), 'Open' (1)"), "{error}");
        assert!(error.contains("1 with none"), "{error}");
    }
}

#[test]
fn with_no_status_in_any_record_the_refusal_says_so() {
    let error = refusal("empty", "", &[]);
    assert!(
        error.contains("record_types.decision.statuses.values"),
        "{error}"
    );
    assert!(error.contains("no record"), "{error}");
}

#[test]
fn a_header_that_does_not_parse_is_not_counted_as_a_record_with_no_status() {
    for (label, records, expected) in [
        (
            "unparsed",
            &[
                ("DECISION-1-a.md", "Status: Agreed"),
                ("DECISION-2-b.md", "Status: [Agreed"),
            ][..],
            "'Agreed' (1), 1 that could not be read",
        ),
        (
            "only-unparsed",
            &[("DECISION-1-a.md", "Status: [Agreed")][..],
            "0 read, 1 that could not be read",
        ),
    ] {
        let error = refusal(label, "", records);
        assert!(error.contains(expected), "{error}");
        assert!(!error.contains("with none"), "{error}");
    }
}
