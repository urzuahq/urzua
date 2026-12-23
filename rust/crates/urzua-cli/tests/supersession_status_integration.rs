//! `statuses.superseded` (`ADR-117`) end to end: a proposal's one-sided link is
//! information `fix` leaves alone until the record is accepted, a status that did
//! not follow its link blocks, and `doctor` suggests the key.

mod common;

use std::path::Path;

const OLD: &str = "docs/adr/ADR-1-old.md";
const NEW: &str = "docs/adr/ADR-2-new.md";
const RECIPROCITY: &str = "relation.supersession-reciprocity";
const PAIR: &str = "relation.pair-reciprocity";
const STATUS: &str = "relation.supersession-status";
const KEY: &str = ", superseded: Superseded";

/// How a type links a replacement and what it replaced.
struct Links {
    declared: &'static str,
    pair: &'static str,
    forward: &'static str,
    inverse: &'static str,
}

const ONE: Links = Links {
    declared: "known_fields: [Swap]\n    relation_fields: {supersession: Swap}",
    pair: "",
    forward: "Swap",
    inverse: "Swap",
};

const TWO: Links = Links {
    declared: "known_fields: [Replaces, Replaced-by]\n    relation_fields: {supersession: Replaces}",
    pair: "relation_pairs:\n  - {name: replacement, forward: Replaces, inverse: Replaced-by, reciprocity: required}\n",
    forward: "Replaces",
    inverse: "Replaced-by",
};

fn config(links: &Links, key: &str, rules: &[&str]) -> String {
    let rules: String = rules.iter().map(|r| format!("  {r}\n")).collect();
    format!(
        "schema_version: 2\nrules:\n{rules}{}record_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Status]\n    {}\n    statuses: {{values: [Proposed, Accepted, Rejected, Superseded], success: [Accepted], failure: [Rejected, Superseded], initial: [Proposed], transitions: {{Proposed: [Accepted, Rejected], Accepted: [Superseded]}}{key}}}\n",
        links.pair, links.declared
    )
}

fn adr(n: u32, status: &str, fields: &str) -> String {
    format!("---\nStatus: {status}\n{fields}---\n# {n} - T\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Filed. | **structural** |\n")
}

fn repo(name: &str, config: &str, files: &[(&str, String)]) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-supersession-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    for (path, text) in files {
        std::fs::write(dir.join(path), text).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["add", "-A"]);
    dir
}

fn run(dir: &Path, args: &[&str]) -> (i32, serde_json::Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let report =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("not JSON ({e}): {out:?}"));
    (out.status.code().unwrap(), report)
}

/// Each finding as its rule, severity and file.
fn found(report: &serde_json::Value) -> Vec<(String, String, String)> {
    let text = |v: &serde_json::Value| v.as_str().unwrap().to_string();
    report["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"))
        .iter()
        .map(|f| (text(&f["rule"]), text(&f["severity"]), text(&f["file"])))
        .collect()
}

fn finding(rule: &str, severity: &str, file: &str) -> (String, String, String) {
    (rule.to_string(), severity.to_string(), file.to_string())
}

const FIX: &[&str] = &[
    "fix", "--apply", "--ids", OLD, "--actor", "agent", "--by", "t",
];

/// A proposal, then its acceptance, for one two-way field and for two fields
/// under either rule that can hold a pair.
#[test]
fn a_proposals_link_is_information_and_fix_writes_the_other_side_once_it_is_accepted() {
    for (name, links, rule) in [
        ("one", &ONE, RECIPROCITY),
        ("two", &TWO, RECIPROCITY),
        ("pair", &TWO, PAIR),
    ] {
        let rules = [format!("{RECIPROCITY}: error"), format!("{PAIR}: error")];
        let enabled: Vec<&str> = match name {
            "pair" => rules.iter().map(String::as_str).collect(),
            _ => vec![rules[0].as_str()],
        };
        let link = format!("{}: ADR-1\n", links.forward);
        for proposal in ["Proposed", "Rejected"] {
            let dir = repo(
                name,
                &config(links, KEY, &enabled),
                &[
                    (OLD, adr(1, "Accepted", "")),
                    (NEW, adr(2, proposal, &link)),
                ],
            );
            let (code, report) = run(&dir, &["check", "--fail-on", "warning"]);
            assert_eq!(
                (code, found(&report)),
                (0, vec![finding(rule, "info", NEW)]),
                "{name} {proposal}: {report}"
            );
            let (_, fix) = run(&dir, &["fix"]);
            assert_eq!(
                fix["repairs"],
                serde_json::json!([]),
                "{name} {proposal}: {fix}"
            );
        }

        let dir = repo(
            name,
            &config(links, KEY, &enabled),
            &[
                (OLD, adr(1, "Accepted", "")),
                (NEW, adr(2, "Accepted", &link)),
            ],
        );
        let (code, report) = run(&dir, &["check"]);
        assert_eq!(code, 1, "{name}: {report}");
        assert!(
            found(&report).contains(&finding(rule, "error", NEW)),
            "{name}: {report}"
        );
        let (code, fix) = run(&dir, FIX);
        assert_eq!(code, 0, "{name}: {fix}");
        let old = std::fs::read_to_string(dir.join(OLD)).unwrap();
        assert!(
            old.contains(&format!("\n{}: ADR-2\n", links.inverse)),
            "{name}: {old}"
        );
        assert!(
            old.contains(&format!("{NEW} {}", links.forward)),
            "{name}: the row names the claim's own field: {old}"
        );
        let (code, report) = run(&dir, &["check"]);
        assert_eq!(
            (code, found(&report)),
            (1, vec![finding(STATUS, "error", OLD)]),
            "{name}: the link is complete and the status is not: {report}"
        );

        std::fs::write(
            dir.join(OLD),
            old.replace("Status: Accepted", "Status: Superseded"),
        )
        .unwrap();
        let (code, report) = run(&dir, &["check"]);
        assert_eq!((code, found(&report)), (0, vec![]), "{name}: {report}");
    }
}

#[test]
fn without_the_key_a_proposals_link_is_still_an_error_and_the_status_is_not_judged() {
    let dir = repo(
        "no-key",
        &config(&ONE, "", &["relation.supersession-reciprocity: error"]),
        &[
            (OLD, adr(1, "Accepted", "")),
            (NEW, adr(2, "Proposed", "Swap: ADR-1\n")),
        ],
    );
    let (code, report) = run(&dir, &["check"]);
    assert_eq!(
        (code, found(&report)),
        (1, vec![finding(RECIPROCITY, "error", NEW)]),
        "{report}"
    );
    let executed = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == STATUS)
        .unwrap();
    assert_eq!(executed["status"], "not-enabled", "{executed}");
}

fn suggestions(dir: &Path) -> Vec<(String, String)> {
    let (_, report) = run(dir, &["doctor"]);
    report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["check"] == "superseded-status-undeclared")
        .map(|c| {
            (
                c["status"].as_str().unwrap().to_string(),
                c["message"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn doctor_suggests_the_key_only_to_a_type_with_a_link_field_and_no_key() {
    let rules = ["header.required-fields: error"];
    let without = repo("doctor-without", &config(&TWO, "", &rules), &[]);
    let found = suggestions(&without);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "info");
    for part in [
        "'adr'",
        "'Replaces' and 'Replaced-by'",
        "statuses.superseded",
        "Accepted",
    ] {
        assert!(found[0].1.contains(part), "{found:?}");
    }
    let with = repo("doctor-with", &config(&TWO, KEY, &rules), &[]);
    assert!(suggestions(&with).is_empty());
    let unlinked = config(&ONE, "", &rules).replace("    known_fields: [Swap]\n", "");
    let unlinked = repo("doctor-unlinked", &unlinked, &[]);
    assert!(suggestions(&unlinked).is_empty());
}

#[test]
fn doctor_warns_of_a_key_whose_rule_is_off() {
    let rules = [
        "header.required-fields: error",
        "relation.supersession-status: off",
    ];
    let dir = repo("doctor-off", &config(&ONE, KEY, &rules), &[]);
    let (_, report) = run(&dir, &["doctor"]);
    assert!(
        report["checks"].as_array().unwrap().iter().any(|c| {
            c["check"] == "declared-entry-rule-off"
                && c["message"]
                    .as_str()
                    .unwrap()
                    .contains("statuses.superseded")
        }),
        "{report}"
    );
}
