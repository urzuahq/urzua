//! `statuses.paused` (`MILE-360`): a status a person writes to park work puts a
//! record in the `paused` state, which is not ready, is left off the roadmap's
//! ready list and the board's Ready column, and does not make a parent disagree
//! with its children. Each case runs the built binary on a fixture and sets the
//! same records against a configuration that does not declare the role.
//!
//! Verifies: MILE-360

mod common;

use serde_json::Value;
use std::path::Path;

const RULE: &str = "status.children-agreement";

fn config(paused: &str) -> String {
    format!(
        "schema_version: 2
rules:
  {RULE}: error
roadmap:
  pairs: [sequencing]
record_types:
  work:
    dir: docs/work
    prefix: WORK
    header_shape: yaml-frontmatter
    required_fields: [Status]
    known_fields: [Part-of, Depends-on, Blocks]
    narrative_fields: []
    pointer_fields:
      - {{name: Part-of, targets: [work], part_of: true}}
      - Depends-on
      - Blocks
    statuses:
      values: [Planned, Active, Paused, Done, Dropped]
      initial: [Planned]
      progress: [Active]
      success: [Done]
      failure: [Dropped]
      transitions:
        Planned: [Active, Paused, Dropped]
        Active: [Paused, Done, Dropped]
        Paused: [Active, Dropped]
{paused}relation_pairs:
  - {{name: sequencing, forward: Depends-on, inverse: Blocks, reciprocity: none, cross_type: false, acyclic: true}}
"
    )
}

fn declared() -> String {
    config("      paused: [Paused]\n")
}

fn undeclared() -> String {
    config("")
}

fn repo(name: &str, config: &str, records: &[(u32, &str, &str)]) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-paused-{name}"));
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    std::fs::create_dir_all(dir.join("docs/work")).unwrap();
    std::fs::write(dir.join(".gitignore"), ".urzua/cache/\n").unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    for (n, status, extra) in records {
        std::fs::write(
            dir.join(format!("docs/work/WORK-{n}-w.md")),
            format!("---\nStatus: {status}\n{extra}---\n# {n} - Work {n}\n"),
        )
        .unwrap();
    }
    common::git(&dir, &["init", "-q", "-b", "main"]);
    common::commit_all(&dir, 0);
    dir
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("{e}: {text} {}", String::from_utf8_lossy(&out.stderr)));
    (out.status.code(), v)
}

fn export(dir: &Path) -> Value {
    run(dir, &["export", "--format", "json"]).1
}

fn roadmap(dir: &Path) -> Value {
    run(dir, &["roadmap"]).1["roadmap"].clone()
}

fn record<'a>(export: &'a Value, id: &str) -> &'a Value {
    export["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("no record {id}"))
}

fn strings(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect()
}

fn findings(v: &Value) -> Vec<&Value> {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == RULE)
        .collect()
}

#[test]
fn a_paused_record_exports_state_paused_and_is_not_ready() {
    let records = [(1, "Paused", "")];
    let on = export(&repo("export-on", &declared(), &records));
    let v = record(&on, "WORK-1");
    assert_eq!(v["state"], "paused", "{v}");
    assert_eq!(v["ready"], false, "{v}");
    assert_eq!(v["state_decided_by"], "record_types.work.statuses.paused");

    let off = export(&repo("export-off", &undeclared(), &records));
    let v = record(&off, "WORK-1");
    assert_eq!(v["state"], "not-started", "{v}");
    assert_eq!(v["ready"], true, "{v}");
}

#[test]
fn the_roadmap_leaves_a_paused_record_off_its_ready_list_and_a_dependent_still_waits() {
    let records = [
        (1, "Paused", ""),
        (2, "Planned", "Depends-on: WORK-1\n"),
        (3, "Planned", ""),
    ];
    let on = roadmap(&repo("roadmap-on", &declared(), &records));
    assert_eq!(strings(&on["ready"]), ["WORK-3"], "{on}");
    let paused = &on["records"]["WORK-1"];
    assert_eq!(paused["ready"], false, "{paused}");
    assert_eq!(paused["wave"], 0, "{paused}");
    let dependent = &on["records"]["WORK-2"];
    assert_eq!(dependent["ready"], false, "{dependent}");
    assert_eq!(dependent["blocked"], true, "{dependent}");
    assert_eq!(dependent["wave"], 1, "{dependent}");
    assert_eq!(strings(&dependent["blocked_by"]), ["WORK-1"], "{dependent}");
    assert_eq!(strings(&on["records"]["WORK-1"]["blocks"]), ["WORK-2"]);

    let off = roadmap(&repo("roadmap-off", &undeclared(), &records));
    assert_eq!(strings(&off["ready"]), ["WORK-1", "WORK-3"], "{off}");
}

fn board_html(dir: &Path) -> String {
    let target = dir.join("out/board.html");
    let out = common::urzua()
        .args(["board", "--out", target.to_str().unwrap()])
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::read_to_string(&target).unwrap()
}

fn tab(html: &str, key: &str) -> Option<String> {
    let at = html.find(&format!("data-f=\"{key}\">"))?;
    let rest = &html[at..];
    let from = rest.find("<i>")? + 3;
    let to = rest.find("</i>")?;
    Some(rest[from..to].to_string())
}

fn section<'a>(html: &'a str, key: &str) -> Option<&'a str> {
    let at = html.find(&format!("data-sec=\"{key}\""))?;
    let rest = &html[at..];
    Some(&rest[..rest.find("</section>")?])
}

#[test]
fn the_board_shows_a_paused_record_outside_ready_under_its_own_label_and_count() {
    let records = [(1, "Paused", ""), (2, "Planned", "")];
    let on = board_html(&repo("board-on", &declared(), &records));
    assert_eq!(tab(&on, "paused").as_deref(), Some("1"), "{on}");
    assert_eq!(tab(&on, "ready").as_deref(), Some("1"));
    let ready = section(&on, "ready").expect("a Ready section");
    assert!(
        ready.contains("WORK-2") && !ready.contains("WORK-1"),
        "{ready}"
    );
    let paused = section(&on, "paused").expect("a Paused section");
    assert!(
        paused.contains("WORK-1") && !paused.contains("WORK-2"),
        "{paused}"
    );

    let off = board_html(&repo("board-off", &undeclared(), &records));
    assert_eq!(tab(&off, "paused"), None);
    assert_eq!(tab(&off, "ready").as_deref(), Some("2"));
}

#[test]
fn a_paused_parent_disagrees_with_neither_a_finished_nor_a_started_child() {
    let records = [
        (1, "Paused", ""),
        (2, "Done", "Part-of: WORK-1\n"),
        (3, "Active", "Part-of: WORK-1\n"),
    ];
    let dir = repo("parent-on", &declared(), &records);
    let (code, v) = run(&dir, &["check"]);
    assert!(findings(&v).is_empty(), "{v}");
    assert_eq!(code, Some(0), "{v}");
    let parent = export(&dir);
    let parent = record(&parent, "WORK-1");
    assert_eq!(parent["state"], "paused");
    assert_eq!(parent["state_disagrees_with_children"], false, "{parent}");
    assert_eq!(parent["children_by_state"]["finished"], 1);
    assert_eq!(parent["children_by_state"]["under-way"], 1);
    assert_eq!(parent["children_by_state"]["paused"], 0);

    let dir = repo("parent-off", &undeclared(), &records);
    let (code, v) = run(&dir, &["check"]);
    assert_eq!(findings(&v).len(), 1, "{v}");
    assert_eq!(code, Some(1), "{v}");
    let parent = export(&dir);
    let parent = record(&parent, "WORK-1");
    assert_eq!(parent["state_disagrees_with_children"], true);
    assert!(
        parent["children_by_state"].get("paused").is_none(),
        "a config that declares no paused status leaves the key out: {parent}"
    );
}

#[test]
fn a_paused_child_under_a_finished_parent_still_counts_open() {
    let dir = repo(
        "child",
        &declared(),
        &[(1, "Done", ""), (2, "Paused", "Part-of: WORK-1\n")],
    );
    let (code, v) = run(&dir, &["check"]);
    let found = findings(&v);
    assert_eq!(found.len(), 1, "{v}");
    assert_eq!(code, Some(1), "{v}");
    let message = found[0]["message"].as_str().unwrap();
    assert!(
        message.contains("1 paused") && message.contains("WORK-2"),
        "{message}"
    );
    let e = export(&dir);
    let parent = record(&e, "WORK-1");
    assert_eq!(parent["state_disagrees_with_children"], true, "{parent}");
    assert_eq!(parent["children_by_state"]["paused"], 1, "{parent}");
}

#[test]
fn a_paused_status_that_is_not_a_value_or_is_in_another_role_is_a_load_error_naming_it() {
    let cases = [
        (
            "      paused: [Parked]\n",
            "'Parked', which is not in `values`",
        ),
        (
            "      paused: [Paused, Done]\n",
            "'Done' is in both `paused` and `success`",
        ),
        (
            "      paused: [Dropped]\n",
            "'Dropped' is in both `paused` and `failure`",
        ),
        (
            "      paused: [Active]\n",
            "'Active' is in both `paused` and `progress`",
        ),
        (
            "      blocked: [Paused]\n      paused: [Paused]\n",
            "'Paused' is in both `paused` and `blocked`",
        ),
    ];
    for (paused, message) in cases {
        let dir = repo("load", &config(paused), &[(1, "Planned", "")]);
        let out = common::urzua()
            .args(["check"])
            .current_dir(&dir)
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!out.status.success(), "{paused}: {text}");
        assert!(text.contains(message), "{paused}: {text}");
    }
}

#[test]
fn explain_types_lists_the_paused_role_beside_the_other_status_roles() {
    let dir = repo("explain", &declared(), &[(1, "Planned", "")]);
    let (_, report) = run(&dir, &["explain", "--types", "--full"]);
    let work = report["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "work")
        .unwrap_or_else(|| panic!("{report}"));
    let states = &work["states"];
    assert!(states["paused"].to_string().contains("Paused"), "{states}");
    assert!(
        states["progress"].to_string().contains("Active"),
        "{states}"
    );
}
