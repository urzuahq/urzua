//! `urzua doctor`'s `symlink-refusal-gate` check (`MILE-236`, `SPEC-15`): the
//! default-on `identity.record-symlink-escapes` is only as strong as the gate on
//! the configuration file that can lower it, so a lowered refusal in a file no
//! path gate covers is a warning.
//!
//! Verifies: MILE-236

mod common;

use std::process::Command;

const RULE: &str = "identity.record-symlink-escapes";
const CHECK: &str = "symlink-refusal-gate";
const GATED: &str = "authority:\n  deciders:\n    maintainers: {logins: [alice]}\n  gates:\n    - {paths: [\".urzua/config.yaml\"], by: maintainers}\n";
const CASE_GATE: &str = "authority:\n  deciders:\n    maintainers: {logins: [alice]}\n  gates:\n    - {paths: [\".URZUA/config.yaml\"], by: maintainers}\n";
const OTHER_GATE: &str = "authority:\n  deciders:\n    maintainers: {logins: [alice]}\n  gates:\n    - {paths: [\".github/workflows\"], by: maintainers}\n";

fn repo(name: &str, level: Option<&str>, authority: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-doctor-symlink-{name}"));
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap()
        .success());
    let rule = level.map_or(String::new(), |l| format!("  {RULE}: {l}\n"));
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!(
            "schema_version: 2\nrules:\n  header.required-fields: error\n{rule}record_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Status]\n{authority}"
        ),
    )
    .unwrap();
    dir
}

fn checks(dir: &std::path::Path) -> (serde_json::Value, Vec<serde_json::Value>) {
    let out = common::urzua()
        .arg("doctor")
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON on stdout");
    let found = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["check"] == CHECK)
        .cloned()
        .collect();
    (report, found)
}

#[test]
fn a_lowered_refusal_in_an_ungated_configuration_is_a_warning_naming_both() {
    for (name, level, authority) in [
        ("warn-none", "warn", ""),
        ("off-none", "off", ""),
        ("info-other", "info", OTHER_GATE),
        // CI's `diff.decider-required` matches a path gate case-sensitively, so
        // a gate spelled in another case requires no decider for this file.
        ("off-case", "off", CASE_GATE),
    ] {
        let dir = repo(name, Some(level), authority);
        let (report, found) = checks(&dir);
        assert_eq!(found.len(), 1, "{name}: {report}");
        assert_eq!(found[0]["status"], "warn", "{name}: {report}");
        let message = found[0]["message"].as_str().unwrap();
        assert!(message.contains(RULE), "{name}: {message}");
        assert!(message.contains(".urzua/config.yaml"), "{name}: {message}");
        assert!(message.contains(level), "{name}: {message}");
    }
}

#[test]
fn a_lowered_refusal_in_a_gated_configuration_is_not_a_warning() {
    let dir = repo("gated", Some("off"), GATED);
    let (report, found) = checks(&dir);
    assert_eq!(found.len(), 1, "{report}");
    assert_eq!(found[0]["status"], "ok", "{report}");
}

#[test]
fn the_refusal_at_its_default_or_raised_says_nothing() {
    for (name, level) in [("absent", None), ("error", Some("error"))] {
        let dir = repo(name, level, "");
        let (report, found) = checks(&dir);
        assert!(found.is_empty(), "{name}: {report}");
    }
}

#[cfg(unix)]
#[test]
fn a_gate_on_a_configuration_that_is_a_link_must_cover_the_file_it_leads_to() {
    let both = GATED.replace(
        "\".urzua/config.yaml\"",
        "\".urzua/config.yaml\", \"conf/urzua.yaml\"",
    );
    for (name, authority, status) in [("link-only", GATED, "warn"), ("both-ends", &both, "ok")] {
        let dir = repo(name, Some("off"), authority);
        std::fs::create_dir_all(dir.join("conf")).unwrap();
        std::fs::rename(dir.join(".urzua/config.yaml"), dir.join("conf/urzua.yaml")).unwrap();
        std::os::unix::fs::symlink("../conf/urzua.yaml", dir.join(".urzua/config.yaml")).unwrap();
        let (report, found) = checks(&dir);
        assert_eq!(found[0]["status"], status, "{name}: {report}");
    }
}
