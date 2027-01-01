//! `urzua init --types` in a repository with no records (`MILE-442`, `SPEC-5`):
//! a rule that finds a broken record is written as `error`, so the first broken
//! record stops `check`; a rule that only advises stays at `warn`, and so does
//! every rule where records already exist.
//!
//! Verifies: SPEC-5

mod common;

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const TYPES: &str = "adr,rfc,spec,prd,milestone,waiver,skill,command";

/// Rules `init` proposes that say something about the configuration, the clone
/// or work still to do, and not that a record is wrong.
const ADVICE: &[&str] = &[
    "config.companion-declaration-missing",
    "config.header-none-has-no-required-fields",
    "config.known-fields-declaration-missing",
    "config.pointer-declaration-missing",
    "config.pointer-field-not-known",
    "config.pointer-narrative-overlap",
    "config.relation-field-not-known",
    "config.schema-version-outdated",
    "config.scope-matches-nothing",
    "field.leading-reserved-indicator",
    "field.pending",
    "field.untrimmed-value",
    "identity.open-pr-collision",
    "relation.target-status-undeclared",
    "sequence.status-agreement",
    "status.unreachable-state",
    "type.dir-matches-nothing",
    "type.record-outside-declared-dir",
    "waiver.matches-nothing",
];

fn repo(label: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-init-levels-{label}"));
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.email", "test@example.com"]);
    common::git(&dir, &["config", "user.name", "test"]);
    common::git(&dir, &["commit", "-q", "--allow-empty", "-m", "start"]);
    dir
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    assert!(out.stderr.is_empty(), "{args:?} wrote on stderr");
    let report =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{args:?}: not JSON: {e}"));
    (out.status.code(), report)
}

fn levels(dir: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(dir.join(".urzua/config.yaml")).unwrap();
    let config: Value = yaml_serde::from_str(&text).unwrap();
    config["rules"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(rule, level)| (rule.clone(), level.as_str().unwrap().to_string()))
        .collect()
}

fn commit(dir: &common::TempDir) {
    common::git(dir, &["add", "-A"]);
    common::git(dir, &["commit", "-q", "-m", "records"]);
}

/// A record of `kind` with every field its profile requires filled in.
fn filed(dir: &Path, kind: &str, title: &str) -> PathBuf {
    let (code, new) = run(dir, &["new", kind, title, "--by", "ana"]);
    assert_eq!(code, Some(0), "{new}");
    let path = dir.join(new["path"].as_str().unwrap());
    let mut text = std::fs::read_to_string(&path).unwrap();
    for field in ["Deciders", "Owner"] {
        text = text.replace(&format!("\n{field}:\n"), &format!("\n{field}: ana\n"));
    }
    std::fs::write(&path, text).unwrap();
    path
}

struct Corpus {
    dir: common::TempDir,
    adr: PathBuf,
    adr2: PathBuf,
    rfc: PathBuf,
    spec: PathBuf,
    mile: PathBuf,
    mile2: PathBuf,
}

fn corpus() -> Corpus {
    let dir = repo("breaks");
    let (code, report) = run(dir.path(), &["init", "--types", TYPES]);
    assert_eq!(code, Some(0), "{report}");
    let at = dir.path();
    let c = Corpus {
        adr: filed(at, "adr", "First choice"),
        adr2: filed(at, "adr", "Second choice"),
        rfc: filed(at, "rfc", "A proposal"),
        spec: filed(at, "spec", "A specification"),
        mile: filed(at, "milestone", "First step"),
        mile2: filed(at, "milestone", "Second step"),
        dir,
    };
    commit(&c.dir);
    c
}

fn swap(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "no {from:?} in\n{text}");
    std::fs::write(path, text.replacen(from, to, 1)).unwrap();
}

/// Appends a header field before the closing fence.
fn field(path: &Path, line: &str) {
    swap(path, "\n---\n#", &format!("\n{line}\n---\n#"));
}

type Break = (&'static str, bool, fn(&Corpus));

/// One way to break a record for each rule `init` writes as `error`. The flag
/// marks a rule that reads the change, so it runs under `--base`.
const BREAKS: &[Break] = &[
    ("header.required-fields", false, |c| {
        swap(&c.adr, "\nAuthor: ana", "")
    }),
    ("field.quality", false, |c| {
        swap(&c.adr, "\nDeciders: ana", "\nDeciders:")
    }),
    ("header.field-set-consistency", false, |c| {
        field(&c.adr, "Colour: red")
    }),
    ("header.field-case-mismatch", false, |c| {
        swap(&c.adr, "\nAuthor: ana", "\nauthor: ana")
    }),
    ("header.case-variant-key", false, |c| {
        field(&c.adr, "author: ana")
    }),
    ("header.pointer-field-clean", false, |c| {
        swap(
            &c.adr2,
            "\nSupersedes:",
            "\nSupersedes: ADR-1 since it is old",
        )
    }),
    ("pointer.resolution", false, |c| {
        swap(&c.adr2, "\nSupersedes:", "\nSupersedes: ADR-99")
    }),
    ("status.undeclared-value", false, |c| {
        swap(&c.adr, "Status: Proposed", "Status: Acepted")
    }),
    ("status.transition-allowed", true, |c| {
        swap(&c.adr, "Status: Proposed", "Status: Superseded")
    }),
    ("filename.title-consistency", false, |c| {
        swap(&c.adr, "\n# 1 ", "\n# 7 ")
    }),
    ("filename.identity-pattern", false, |c| {
        std::fs::write(c.dir.path().join("docs/adr/a-note.md"), "# A note\n").unwrap();
        common::git(&c.dir, &["add", "-A"]);
    }),
    ("identity.collision", false, |c| {
        let copy = c.dir.path().join("docs/adr/ADR-1-another.md");
        std::fs::copy(&c.adr, copy).unwrap();
        common::git(&c.dir, &["add", "-A"]);
    }),
    ("relation.supersession-reciprocity", false, |c| {
        swap(&c.adr, "Status: Proposed", "Status: Accepted");
        swap(&c.adr2, "Status: Proposed", "Status: Accepted");
        swap(&c.adr2, "\nSupersedes:", "\nSupersedes: ADR-1");
    }),
    ("relation.supersession-status", false, |c| {
        swap(&c.adr, "Status: Proposed", "Status: Accepted");
        swap(&c.adr, "\nSuperseded-by:", "\nSuperseded-by: ADR-2");
        swap(&c.adr2, "Status: Proposed", "Status: Accepted");
        swap(&c.adr2, "\nSupersedes:", "\nSupersedes: ADR-1");
    }),
    ("relation.cross-type-disallowed", false, |c| {
        swap(&c.rfc, "\nSupersedes:", "\nSupersedes: ADR-1")
    }),
    ("revision-log.change-class-required", false, |c| {
        swap(&c.adr, "| **structural** |", "| |")
    }),
    ("revision-log.version-bump-required", true, |c| {
        let text = std::fs::read_to_string(&c.spec).unwrap();
        std::fs::write(
            &c.spec,
            format!(
                "{}\n> | 2026-01-02 | Changed. | **substantive** |\n",
                text.trim_end()
            ),
        )
        .unwrap();
    }),
    ("section.required", false, |c| {
        swap(&c.mile, "\n## Done means", "\n## Scope")
    }),
    ("section.duplicate", false, |c| {
        swap(&c.mile, "\n## Why", "\n## What")
    }),
    ("section.level-skipped", false, |c| {
        swap(&c.mile, "\n## What", "\n### Detail\n\n## What")
    }),
    ("sequence.cycle", false, |c| {
        field(&c.mile, "Depends-on: MILE-2");
        field(&c.mile2, "Depends-on: MILE-1");
    }),
    // Left to `pointer.resolution` while that is on, so it is judged without it.
    ("sequence.unresolved-blocker", false, |c| {
        let config = c.dir.path().join(".urzua/config.yaml");
        swap(
            &config,
            "pointer.resolution: error",
            "pointer.resolution: off",
        );
        field(&c.mile, "Depends-on: MILE-99");
    }),
];

#[test]
fn a_record_broken_in_each_way_an_error_rule_covers_fails_check_in_a_fresh_repository() {
    let c = corpus();
    let (code, clean) = run(c.dir.path(), &["check", "--base", "HEAD"]);
    assert_eq!(code, Some(0), "{clean}");
    assert_eq!(clean["findings"], serde_json::json!([]), "{clean}");

    for (rule, base, break_it) in BREAKS {
        break_it(&c);
        let args: &[&str] = if *base {
            &["check", "--base", "HEAD"]
        } else {
            &["check"]
        };
        let (code, report) = run(c.dir.path(), args);
        let severities: Vec<&str> = report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["rule"] == *rule)
            .filter_map(|f| f["severity"].as_str())
            .collect();
        assert!(
            severities.contains(&"error"),
            "{rule}: {severities:?}\n{}",
            report["findings"]
        );
        assert_eq!(code, Some(1), "{rule}");
        common::git(&c.dir, &["reset", "-q", "--hard"]);
        common::git(&c.dir, &["clean", "-qfd"]);
    }

    let broken: BTreeSet<&str> = BREAKS.iter().map(|(rule, ..)| *rule).collect();
    for (rule, level) in levels(c.dir.path()) {
        let expected = if broken.contains(rule.as_str()) {
            "error"
        } else {
            assert!(
                ADVICE.contains(&rule.as_str()),
                "{rule} is neither broken above nor listed as advice"
            );
            "warn"
        };
        assert_eq!(level, expected, "{rule}");
    }
}

#[test]
fn a_record_that_exists_keeps_every_rule_at_warn() {
    for (kind, file) in [
        ("adr", "docs/adr/ADR-1-x.md"),
        ("adr", "docs/adr/a-decision-with-no-number.md"),
        ("skill", "docs/skill/deploy/SKILL.md"),
    ] {
        let dir = repo("existing");
        let path = dir.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "---\nStatus: Accepted\n---\n# 1 — X\n").unwrap();
        commit(&dir);
        let (code, report) = run(dir.path(), &["init", "--types", kind]);
        assert_eq!(code, Some(0), "{report}");
        for (rule, level) in levels(dir.path()) {
            // On at `error` by declaration wherever a type can be superseded.
            if rule != "relation.supersession-status" {
                assert_eq!(level, "warn", "{file}: {rule}");
            }
        }
    }

    let dir = repo("adopt");
    std::fs::create_dir_all(dir.path().join("docs/adr")).unwrap();
    std::fs::write(
        dir.path().join("docs/adr/ADR-1-x.md"),
        "---\nStatus: Accepted\n---\n# 1 — X\n",
    )
    .unwrap();
    commit(&dir);
    run(dir.path(), &["init"]);
    assert!(levels(dir.path()).values().all(|l| l == "warn"));
}

/// The levels depend on whether a record exists, so the same command run again
/// once one does is still the run that wrote the file, not a different one.
#[test]
fn a_rerun_after_the_first_record_is_still_a_no_op() {
    let dir = repo("rerun");
    run(dir.path(), &["init", "--types", "adr"]);
    filed(dir.path(), "adr", "First");
    commit(&dir);
    let before = std::fs::read(dir.path().join(".urzua/config.yaml")).unwrap();
    let (code, report) = run(dir.path(), &["init", "--types", "adr"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["written"], false);
    assert_eq!(
        std::fs::read(dir.path().join(".urzua/config.yaml")).unwrap(),
        before
    );
}
