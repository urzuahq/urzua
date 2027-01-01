//! `urzua doctor` says that a failing gate stops a merge only where the host
//! requires the check, which urzua cannot see (`MILE-442`, `SPEC-15`).
//!
//! Verifies: SPEC-15

mod common;

use serde_json::Value;

fn doctor(label: &str, settings: &str) -> Value {
    let dir = common::TempDir::new(&format!("urzua-doctor-required-{label}"));
    common::git(&dir, &["init", "-q"]);
    std::fs::create_dir_all(dir.path().join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.path().join(".urzua")).unwrap();
    std::fs::write(
        dir.path().join(".urzua/config.yaml"),
        format!("schema_version: 2\n{settings}record_types:\n  adr: {{dir: docs/adr, header_shape: yaml-frontmatter, required_fields: [Status]}}\n"),
    )
    .unwrap();
    let out = common::urzua()
        .arg("doctor")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(out.stderr.is_empty());
    assert_eq!(out.status.code(), Some(0));
    serde_json::from_slice(&out.stdout).unwrap()
}

fn notice(report: &Value) -> Option<&Value> {
    report["notices"]
        .as_array()?
        .iter()
        .find(|n| n["subject"] == "host-required-check")
}

const NOTHING_BY_DEFAULT: &str =
    "identity.record-symlink-escapes: warn, diff.pin-changed-unattested: warn";

#[test]
fn a_configuration_that_can_fail_the_run_gets_the_notice_and_one_that_cannot_does_not() {
    for (label, settings, expected) in [
        ("error", "rules: {header.required-fields: error}\n", true),
        (
            "warn",
            &*format!("rules: {{header.required-fields: warn, {NOTHING_BY_DEFAULT}}}\n"),
            false,
        ),
        (
            "fail-on-warning",
            &*format!(
                "fail_on: warning\nrules: {{header.required-fields: warn, {NOTHING_BY_DEFAULT}}}\n"
            ),
            true,
        ),
    ] {
        let report = doctor(label, settings);
        let found = notice(&report);
        assert_eq!(found.is_some(), expected, "{label}: {report}");
        let Some(found) = found else { continue };
        assert_eq!(found["severity"], "info");
        let message = found["message"].as_str().unwrap();
        assert!(message.contains("requires"), "{message}");
        assert!(message.contains("cannot see"), "{message}");
        assert!(message.contains("docs/reference/ci.md"), "{message}");
    }
}
