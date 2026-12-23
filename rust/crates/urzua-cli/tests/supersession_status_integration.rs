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

const STATUSES: &str = "values: [Proposed, Accepted, Rejected, Superseded], success: [Accepted], failure: [Rejected, Superseded], initial: [Proposed]";
const MOVES: &str = ", transitions: {Proposed: [Accepted, Rejected], Accepted: [Superseded]}";
const SWAP: &str = "known_fields: [Swap]\n    relation_fields: {supersession: Swap}";
const PAIRED: &str =
    "known_fields: [Replaces, Replaced-by]\n    relation_fields: {supersession: Replaces}";

/// Types `a` and `b`, each with its own link fields and `statuses` tail, and
/// the editor hook on.
fn two_types(a: (&str, &str), b: (&str, &str), rules: &str) -> String {
    let types: String = [("a", a), ("b", b)]
        .iter()
        .map(|(name, (links, tail))| {
            format!("  {name}:\n    dir: docs/{name}\n    prefix: {}\n    required_fields: [Status]\n    {links}\n    statuses: {{{STATUSES}{tail}}}\n", name.to_uppercase())
        })
        .collect();
    let pair = if types.contains("Replaces") {
        TWO.pair
    } else {
        ""
    };
    format!("schema_version: 2\nrules:\n  header.required-fields: error\n{rules}{pair}harness:\n  adapters: [claude-code]\n  guardrails:\n    editor-hook: {{enabled: true}}\nrecord_types:\n{types}")
}

fn at(id: &str) -> String {
    let (kind, n) = id.split_once('-').unwrap();
    format!("docs/{}/{kind}-{n}-x.md", kind.to_lowercase())
}

/// `id`'s text: a status and its link lines.
fn text(id: &str, status: &str, links: &str) -> String {
    adr(
        id.split_once('-').unwrap().1.parse().unwrap(),
        status,
        links,
    )
}

fn types_repo(name: &str, config: &str, records: &[(&str, &str, &str)]) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-supersession-{name}"));
    for d in ["docs/a", "docs/b", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    for (id, status, links) in records {
        std::fs::write(dir.join(at(id)), text(id, status, links)).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["add", "-A"]);
    dir
}

/// One Write through the installed Claude Code hook; the edit lands only when
/// the hook lets it. Returns whether it did, and what the hook printed.
fn hook_write(dir: &Path, id: &str, status: &str, links: &str) -> (bool, String) {
    use std::io::Write;
    let content = text(id, status, links);
    let file = dir.join(at(id));
    let payload = serde_json::json!({
        "hook_event_name": "PreToolUse", "tool_name": "Write", "cwd": dir.to_string_lossy(),
        "tool_input": {"file_path": file.to_string_lossy(), "content": content},
    });
    let mut child = common::urzua()
        .args(["harness", "hook", "claude-code", "edit"])
        .env("CLAUDE_PROJECT_DIR", dir)
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let printed = String::from_utf8(out.stdout).unwrap();
    assert!(!printed.contains("NOT judged"), "{printed}");
    let denied = printed.contains("\"deny\"");
    if !denied {
        std::fs::write(file, content).unwrap();
    }
    (!denied, printed)
}

/// (old, new) with either one holding the lower number, across and within types.
const NUMBERINGS: [(&str, &str); 4] = [
    ("A-40", "B-3"),
    ("A-3", "B-40"),
    ("A-2", "A-1"),
    ("A-1", "A-2"),
];

#[test]
fn the_hook_lets_a_replacement_be_accepted_and_then_the_old_record_move() {
    let tail = format!("{MOVES}{KEY}");
    let reciprocity = "  relation.supersession-reciprocity: error\n";
    for (links, to_old, to_new) in [(SWAP, "Swap", "Swap"), (PAIRED, "Replaces", "Replaced-by")] {
        for (old, new) in NUMBERINGS {
            let config = two_types((links, &tail), (links, &tail), reciprocity);
            let old_link = format!("{to_new}: {new}\n");
            let new_link = format!("{to_old}: {old}\n");
            let dir = types_repo(
                "hook",
                &config,
                &[(old, "Accepted", &old_link), (new, "Proposed", &new_link)],
            );
            let case = format!("{old} replaced by {new} through {to_old}");

            let (landed, said) = hook_write(&dir, old, "Superseded", &old_link);
            assert!(!landed, "{case}: no accepted replacement yet: {said}");
            assert!(said.contains(STATUS), "{case}: {said}");

            let (landed, said) = hook_write(&dir, new, "Accepted", &new_link);
            assert!(landed, "{case}: {said}");
            let (code, report) = run(&dir, &["check"]);
            assert_eq!(code, 1, "{case}: {report}");
            assert_eq!(found(&report).len(), 1, "{case}: {report}");
            assert_eq!(found(&report)[0].0, STATUS, "{case}: {report}");

            let (landed, said) = hook_write(&dir, old, "Superseded", &old_link);
            assert!(landed, "{case}: {said}");
            let (code, report) = run(&dir, &["check"]);
            assert_eq!((code, found(&report)), (0, vec![]), "{case}: {report}");
        }
    }
}

#[test]
fn accepting_a_replacement_the_old_record_does_not_name_back_lands_too() {
    let tail = format!("{MOVES}{KEY}");
    let reciprocity = "  relation.supersession-reciprocity: error\n";
    for b_links in [SWAP, PAIRED] {
        let config = two_types((b_links, &tail), (SWAP, &tail), reciprocity);
        let dir = types_repo(
            "hook-one-sided",
            &config,
            &[
                ("A-40", "Accepted", ""),
                ("B-3", "Proposed", "Swap: A-40\n"),
            ],
        );
        let (landed, said) = hook_write(&dir, "B-3", "Accepted", "Swap: A-40\n");
        assert!(landed, "{b_links}: {said}");
        assert!(said.contains("Now required"), "{b_links}: {said}");
    }
}

#[test]
fn the_hook_still_refuses_the_pair_when_the_edit_does_not_accept_the_record() {
    let tail = format!("{MOVES}, superseded: Superseded");
    let config = two_types((SWAP, &tail), (SWAP, &tail), "");
    let accepted = types_repo(
        "hook-linking",
        &config,
        &[("A-1", "Accepted", ""), ("B-2", "Accepted", "")],
    );
    let (landed, said) = hook_write(&accepted, "A-1", "Accepted", "Swap: B-2\n");
    assert!(!landed, "linking two accepted records: {said}");

    let back = types_repo(
        "hook-back",
        &config,
        &[
            ("A-1", "Superseded", "Swap: B-2\n"),
            ("B-2", "Accepted", "Swap: A-1\n"),
        ],
    );
    let (landed, said) = hook_write(&back, "A-1", "Accepted", "Swap: B-2\n");
    assert!(
        !landed,
        "a superseded record that reads accepted again: {said}"
    );

    let reciprocity = "  relation.supersession-reciprocity: error\n";
    let broken = types_repo(
        "hook-other-error",
        &two_types((SWAP, &tail), (SWAP, &tail), reciprocity),
        &[
            ("A-1", "Proposed", "Swap: B-2\n"),
            ("B-2", "Accepted", "Swap: A-1\n"),
        ],
    );
    let (landed, said) = hook_write(&broken, "A-1", "Accepted", "Swap: B-2, B-9\n");
    assert!(!landed, "another error in the same edit: {said}");
    assert!(said.contains("B-9"), "{said}");
}

/// The review's case: `B-1` replaced `A-1` and says so in a two-way field.
#[test]
fn a_two_way_claim_on_a_type_with_two_fields_gets_no_guessed_direction() {
    let tail = format!("{MOVES}{KEY}");
    let reciprocity = "  relation.supersession-reciprocity: error\n";
    for (a_tail, b_tail) in [(&*tail, &*tail), (MOVES, &*tail), (&*tail, MOVES)] {
        let config = two_types((PAIRED, a_tail), (SWAP, b_tail), reciprocity);
        let dir = types_repo(
            "undirected",
            &config,
            &[("A-1", "Accepted", ""), ("B-1", "Accepted", "Swap: A-1\n")],
        );
        let (_, report) = run(&dir, &["check"]);
        let claim = report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["rule"] == RECIPROCITY)
            .unwrap_or_else(|| panic!("{report}"));
        let message = claim["message"].as_str().unwrap();
        assert!(claim.get("suggested_action").is_none(), "{claim}");
        assert!(
            message.contains("to Replaced-by if B-1 replaced A-1"),
            "{message}"
        );
        assert!(
            message.contains("to Replaces if A-1 replaced B-1"),
            "{message}"
        );
        let (_, fix) = run(&dir, &["fix"]);
        assert_eq!(fix["repairs"], serde_json::json!([]), "{fix}");

        std::fs::write(
            dir.join(at("A-1")),
            text("A-1", "Accepted", "Replaced-by: B-1\n"),
        )
        .unwrap();
        let (_, report) = run(&dir, &["check"]);
        assert!(
            found(&report).iter().all(|f| f.0 != RECIPROCITY),
            "the direction A-1 states settles it: {report}"
        );
    }
}

/// The other way round the claim states the direction, and the two-way field
/// that echoes it needs none.
#[test]
fn a_directed_claim_is_echoed_in_the_other_types_two_way_field() {
    let tail = format!("{MOVES}{KEY}");
    for rule in [RECIPROCITY, PAIR] {
        let config = two_types(
            (PAIRED, &tail),
            (SWAP, &tail),
            &format!("  {rule}: error\n"),
        );
        let dir = types_repo(
            "directed",
            &config,
            &[
                ("A-1", "Accepted", "Replaces: B-1\n"),
                ("B-1", "Accepted", ""),
            ],
        );
        let target = at("B-1");
        let (code, fix) = run(
            &dir,
            &[
                "fix", "--apply", "--ids", &target, "--actor", "agent", "--by", "t",
            ],
        );
        assert_eq!(code, 0, "{rule}: {fix}");
        let old = std::fs::read_to_string(dir.join(&target)).unwrap();
        assert!(old.contains("\nSwap: A-1\n"), "{rule}: {old}");
        assert!(
            old.contains(&format!("{} Replaces", at("A-1"))),
            "{rule}: {old}"
        );
        let (_, report) = run(&dir, &["check"]);
        assert_eq!(
            found(&report),
            [finding(STATUS, "error", &target)],
            "{rule}"
        );
    }
}

#[test]
fn a_pair_only_the_old_type_opted_into_is_read_by_direction_from_both_sides() {
    let tail = format!("{MOVES}{KEY}");
    let config = two_types(
        (PAIRED, &tail),
        (PAIRED, MOVES),
        "  relation.supersession-reciprocity: error\n",
    );
    let dir = types_repo(
        "half-opted",
        &config,
        &[
            ("A-1", "Superseded", "Replaced-by: B-1\n"),
            ("B-1", "Accepted", "Replaces: A-1\n"),
        ],
    );
    let (code, report) = run(&dir, &["check"]);
    assert_eq!((code, found(&report)), (0, vec![]), "{report}");
    let (_, fix) = run(&dir, &["fix"]);
    assert_eq!(fix["repairs"], serde_json::json!([]), "{fix}");

    let target = at("A-1");
    std::fs::write(dir.join(&target), text("A-1", "Superseded", "")).unwrap();
    let (code, fix) = run(
        &dir,
        &[
            "fix", "--apply", "--ids", &target, "--actor", "agent", "--by", "t",
        ],
    );
    assert_eq!(code, 0, "{fix}");
    let old = std::fs::read_to_string(dir.join(&target)).unwrap();
    assert!(old.contains("\nReplaced-by: B-1\n"), "{old}");
    assert!(!old.contains("\nReplaces:"), "{old}");
    assert!(old.contains(&format!("{} Replaces", at("B-1"))), "{old}");
}

#[test]
fn a_claim_in_both_fields_is_cited_from_the_field_it_answers() {
    let tail = format!("{MOVES}{KEY}");
    let config = two_types(
        (PAIRED, &tail),
        (PAIRED, &tail),
        "  relation.supersession-reciprocity: error\n",
    );
    let both = "Replaces: A-1\nReplaced-by: A-1\n";
    let dir = types_repo(
        "both-fields",
        &config,
        &[("A-1", "Accepted", ""), ("B-1", "Accepted", both)],
    );
    let target = at("A-1");
    let (code, fix) = run(
        &dir,
        &[
            "fix", "--apply", "--ids", &target, "--actor", "agent", "--by", "t",
        ],
    );
    assert_eq!(code, 0, "{fix}");
    let old = std::fs::read_to_string(dir.join(&target)).unwrap();
    for (written, cited) in [("Replaces", "Replaced-by"), ("Replaced-by", "Replaces")] {
        let row = old
            .lines()
            .find(|l| l.starts_with("> |") && l.contains(&format!("wrote `{written}: B-1`")))
            .unwrap_or_else(|| panic!("{old}"));
        assert!(row.contains(&format!("{} {cited}", at("B-1"))), "{row}");
    }
}

#[test]
fn a_move_the_transitions_do_not_allow_is_said_and_not_suggested() {
    let stuck =
        ", transitions: {Proposed: [Accepted, Rejected, Superseded]}, superseded: Superseded";
    let config = two_types((PAIRED, stuck), (PAIRED, stuck), "");
    let dir = types_repo(
        "stuck",
        &config,
        &[
            ("A-1", "Accepted", "Replaced-by: B-1\n"),
            ("B-1", "Accepted", "Replaces: A-1\n"),
        ],
    );
    let (_, report) = run(&dir, &["check"]);
    let stuck = &report["findings"][0];
    let message = stuck["message"].as_str().unwrap();
    assert_eq!(stuck["rule"], STATUS, "{report}");
    assert!(stuck.get("suggested_action").is_none(), "{stuck}");
    assert!(
        message.contains("do not allow a move from 'Accepted' to 'Superseded'"),
        "{message}"
    );
    assert!(!message.contains("set Status"), "{message}");
}

#[test]
fn doctors_hint_names_the_reciprocity_rule_while_it_is_off() {
    let off = repo(
        "doctor-both",
        &config(&ONE, "", &["header.required-fields: error"]),
        &[],
    );
    assert!(suggestions(&off)[0].1.contains(RECIPROCITY));
    let on = [format!("{RECIPROCITY}: error")];
    let on = repo("doctor-one", &config(&ONE, "", &[&on[0]]), &[]);
    assert!(!suggestions(&on)[0].1.contains(RECIPROCITY));
}
