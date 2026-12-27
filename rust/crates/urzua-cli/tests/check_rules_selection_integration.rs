//! `check --rules` and `rules_selected` (MILE-190), and `check` over this
//! repository's own corpus. Real git-repo fixtures, real binary.

mod common;

use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git should run");
    assert!(status.success(), "git {args:?} failed");
}

fn urzua(dir: &Path, args: &[&str]) -> (i32, serde_json::Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    let v = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"));
    (out.status.code().unwrap(), v)
}

fn repo(name: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-check-rules-{name}"));
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "t"]);
    dir
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "fixture"]);
}

const CONFIG: &str = "schema_version: 2\nrules: {header.required-fields: error, pointer.resolution: error, relation.supersession-reciprocity: error, field.pending: off}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\", \"Date\"]\n    known_fields: [\"Supersedes / Superseded-by\"]\n";

/// ADR-1 lacks `Date` (header.required-fields) and claims to supersede ADR-2,
/// which never points back (relation.supersession-reciprocity).
fn violating(name: &str) -> common::TempDir {
    let dir = repo(name);
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    std::fs::write(
        dir.join("docs/adr/ADR-1-x.md"),
        "---\nStatus: Accepted\nSupersedes / Superseded-by: ADR-2\n---\n# 1 — X\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("docs/adr/ADR-2-y.md"),
        "---\nStatus: Superseded\nDate: 2026-01-01\n---\n# 2 — Y\n",
    )
    .unwrap();
    commit(&dir);
    dir
}

fn executed(v: &serde_json::Value) -> Vec<String> {
    v["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["rule"].as_str().unwrap().to_string())
        // The refusal that cannot be turned off runs under every selection
        // (`identity.record-symlink-escapes`, SPEC-2); these tests count the rules
        // a selection chose.
        .filter(|rule| rule != "identity.record-symlink-escapes")
        .collect()
}

fn finding_rules(v: &serde_json::Value) -> Vec<String> {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn an_unfiltered_run_reports_rules_selected_as_null() {
    let dir = violating("unfiltered");
    let (_, v) = urzua(&dir, &["check"]);
    assert!(v.as_object().unwrap().contains_key("rules_selected"), "{v}");
    assert!(v["rules_selected"].is_null(), "{v}");
}

#[test]
fn rules_restricts_the_run_names_the_filter_and_omits_the_rest() {
    let dir = violating("selected");
    let (code, v) = urzua(
        &dir,
        &["check", "--rules", "relation.supersession-reciprocity"],
    );
    assert_eq!(
        v["rules_selected"],
        serde_json::json!(["relation.supersession-reciprocity"])
    );
    // The excluded rules are omitted: not reported as `not-enabled`, which
    // would say the repository declined a policy it declared.
    assert_eq!(
        executed(&v),
        vec!["relation.supersession-reciprocity"],
        "{v}"
    );
    assert_eq!(
        finding_rules(&v),
        vec!["relation.supersession-reciprocity"],
        "{v}"
    );
    assert_eq!(code, 1, "an error in the selected set exits 1: {v}");
}

#[test]
fn status_and_the_exit_code_are_computed_over_the_selected_set() {
    let dir = violating("exit");
    // header.required-fields is violated, but pointer.resolution is not and is
    // the only rule selected.
    let (code, v) = urzua(&dir, &["check", "--rules", "pointer.resolution"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["status"], "ok", "{v}");
    assert!(finding_rules(&v).is_empty(), "{v}");
    // The full run still fails.
    let (full, _) = urzua(&dir, &["check"]);
    assert_eq!(full, 1);
}

#[test]
fn several_ids_keep_the_order_given_and_a_repeat_is_one() {
    let dir = violating("several");
    let (_, v) = urzua(
        &dir,
        &[
            "check",
            "--rules",
            "pointer.resolution,header.required-fields,pointer.resolution",
        ],
    );
    assert_eq!(
        v["rules_selected"],
        serde_json::json!(["pointer.resolution", "header.required-fields"]),
        "{v}"
    );
    assert_eq!(executed(&v).len(), 2, "{v}");
}

#[test]
fn a_rule_the_config_does_not_declare_is_an_invocation_error() {
    let dir = violating("undeclared");
    // `section.required` is a rule this build ships; the config does not declare it.
    let (code, v) = urzua(&dir, &["check", "--rules", "section.required"]);
    assert_eq!(code, 2, "{v}");
    assert_eq!(v["status"], "not-run", "{v}");
    let err = v["error"].as_str().unwrap();
    assert!(
        err.contains("section.required") && err.contains("not declared"),
        "{err}"
    );
}

#[test]
fn a_rule_this_build_does_not_ship_and_an_empty_entry_are_invocation_errors() {
    let dir = violating("unknown");
    let (code, v) = urzua(&dir, &["check", "--rules", "no.such-rule"]);
    assert_eq!(code, 2, "{v}");
    assert!(v["error"].as_str().unwrap().contains("no.such-rule"), "{v}");
    let (code, v) = urzua(
        &dir,
        &[
            "check",
            "--rules",
            "pointer.resolution,,header.required-fields",
        ],
    );
    assert_eq!(code, 2, "{v}");
}

#[test]
fn selection_never_enables_a_declared_off_rule() {
    let dir = violating("off");
    let (code, v) = urzua(&dir, &["check", "--rules", "field.pending"]);
    // The rule is declared `off`: it is listed as not-enabled, nothing ran.
    assert_eq!(executed(&v), vec!["field.pending"], "{v}");
    assert_eq!(v["rules_executed"][0]["status"], "not-enabled", "{v}");
    assert_eq!(v["status"], "not-run", "{v}");
    assert_eq!(code, 2);
}
/// The own-corpus checks run `check` over this repository's own corpus and
/// config, not only over fixtures: a full run is clean, and `check --rules`
/// restricts the run to the named declared rules and computes the exit code
/// over them.
#[test]
fn this_repositorys_own_corpus_checks_clean_and_check_rules_restricts_the_run() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");

    let own = |args: &[&str]| {
        let out = common::check_own_corpus(&root, args);
        let v: serde_json::Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"));
        (out.status.code().unwrap(), v)
    };
    let (full_code, full) = own(&["check"]);
    assert_eq!(full_code, 0, "this repository checks clean: {full}");
    assert!(full["rules_selected"].is_null(), "{full}");
    let all = executed(&full);
    assert!(all.len() > 20, "only {} rules ran", all.len());

    let selected = ["status.delivery-agreement", "pointer.resolution"];
    for rule in &selected {
        assert!(all.iter().any(|r| r == rule), "{rule} is declared here");
    }
    let (code, v) = own(&["check", "--rules", &selected.join(",")]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["rules_selected"], serde_json::json!(selected), "{v}");
    assert_eq!(v["status"], "ok", "{v}");
    let mut ran = executed(&v);
    ran.sort();
    let mut expected: Vec<String> = selected.iter().map(|s| s.to_string()).collect();
    expected.sort();
    assert_eq!(ran, expected, "the other rules are omitted");

    let (bad, report) = urzua(&root, &["check", "--rules", "no.such-rule"]);
    assert_eq!(bad, 2, "{report}");
    assert_eq!(report["status"], "not-run", "{report}");
}

/// Every acceptance case that runs `check` over this repository's own corpus pins the
/// evaluation date, so none of them goes red when a claim expires (ADR-97 leaves expiry to
/// the records gate, on the real clock).
#[test]
fn every_own_corpus_acceptance_case_pins_the_evaluation_date() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/acceptance/corpora/corpus-zero/expectations");
    let mut own = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        if !text.contains("corpus: \"@repo\"") {
            continue;
        }
        own += 1;
        let line = text.lines().find(|l| l.starts_with("invocation:")).unwrap();
        assert!(
            line.contains(&format!("--as-of, \"{}\"", common::OWN_CORPUS_DATE)),
            "{} does not pin --as-of to the own-corpus date: {line}",
            path.display()
        );
    }
    assert!(own >= 20, "only {own} own-corpus cases found");
}

/// The date those cases and the tests over this repository's records run at (BUG-326).
#[test]
fn the_own_corpus_date_is_the_day_of_the_newest_renewal() {
    let dir = common::TempDir::new("urzua-own-corpus-date");
    let record = |name: &str, text: &str| {
        let path = dir.join("docs").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let date = || common::newest_renewal(&dir, "2027-03-01");

    record(
        "bugs/BUG-1-x.md",
        "---\nStatus: Fixed\nExpires: 2027-02-01\n---\n# 1\n\nLast-audited: 2027-02-02\n",
    );
    assert_eq!(date(), "2026-11-09", "no record was renewed");
    record("specs/SPEC-1-x.md", "---\nLast-audited: 2026-10-01\n---\n");
    assert_eq!(date(), "2026-11-09", "a renewal before the first date");
    record(
        "milestones/MILE-1-x.md",
        "---\nLast-audited: 2026-12-27\n---\n",
    );
    record("adr/ADR-1-x.md", "---\nLast-audited: '2027-01-02'\n---\n");
    record("adr/ADR-2-x.md", "---\nLast-audited: 2026-12-30\n---\n");
    assert_eq!(date(), "2027-01-02", "the newest of several");
    record("adr/ADR-3-x.md", "---\nLast-audited: 2027-03-02\n---\n");
    record("adr/ADR-4-x.md", "---\nLast-audited: pending\n---\n");
    assert_eq!(
        date(),
        "2027-01-02",
        "a day ahead, or no date, is left to check"
    );
}
