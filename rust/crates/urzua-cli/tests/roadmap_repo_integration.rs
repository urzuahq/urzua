//! MILE-410: `urzua roadmap --repo` (`RFC-50`). Two repositories, each with its
//! own configuration and status vocabulary, merge into one roadmap; a
//! dependency written `<repository>:<id>` resolves to a record in the other and
//! orders waves and the ready set across them. A citation of a repository that
//! is not read stays an unresolved note, never a silent drop.
//!
//! Verifies: MILE-410

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::Duration;

use serde_json::Value;

const ALPHA_CONFIG: &str = "schema_version: 2
roadmap:
  pairs: [sequencing]
record_types:
  milestone:
    dir: docs/milestones
    prefix: MILE
    required_fields: [Status]
    known_fields: [Depends-on, Blocks]
    pointer_fields: [Depends-on, Blocks]
    narrative_fields: []
    statuses:
      values: [Planned, Done]
      success: [Done]
relation_pairs:
  - {name: sequencing, forward: Depends-on, inverse: Blocks, reciprocity: none, cross_type: true, acyclic: true}
";

/// A different type, prefix and vocabulary: `Shipped` finishes a task here and
/// means nothing in the other repository.
const BETA_CONFIG: &str = "schema_version: 2
roadmap:
  pairs: [sequencing]
record_types:
  task:
    dir: docs/tasks
    prefix: TASK
    required_fields: [Status]
    known_fields: [Depends-on, Blocks]
    pointer_fields: [Depends-on, Blocks]
    narrative_fields: []
    statuses:
      values: [Open, Shipped, Dropped]
      success: [Shipped]
      failure: [Dropped]
relation_pairs:
  - {name: sequencing, forward: Depends-on, inverse: Blocks, reciprocity: none, cross_type: true, acyclic: true}
";

struct Fixture {
    root: common::TempDir,
}

impl Fixture {
    fn alpha(&self) -> PathBuf {
        self.root.join("alpha")
    }
    fn beta(&self) -> PathBuf {
        self.root.join("beta")
    }
}

fn write_record(repo: &Path, dir: &str, file: &str, header: &str) {
    std::fs::create_dir_all(repo.join(dir)).unwrap();
    std::fs::write(
        repo.join(dir).join(file),
        format!("---\n{header}---\n# {file}\n"),
    )
    .unwrap();
}

fn milestone(f: &Fixture, n: u32, header: &str) {
    write_record(
        &f.alpha(),
        "docs/milestones",
        &format!("MILE-{n}-m.md"),
        header,
    );
}

fn task(f: &Fixture, n: u32, header: &str) {
    write_record(&f.beta(), "docs/tasks", &format!("TASK-{n}-t.md"), header);
}

/// alpha: MILE-1 waits on beta's TASK-1 (open), MILE-2 on MILE-1, MILE-3 on
/// beta's TASK-2 (Shipped), MILE-4 on nothing. beta: TASK-3 blocks alpha's
/// MILE-4, written from the inverse side.
fn fixture(label: &str) -> Fixture {
    let f = Fixture {
        root: common::TempDir::new(&format!("urzua-roadmap-repo-{label}")),
    };
    for (repo, config) in [(f.alpha(), ALPHA_CONFIG), (f.beta(), BETA_CONFIG)] {
        std::fs::create_dir_all(repo.join(".urzua")).unwrap();
        std::fs::write(repo.join(".urzua/config.yaml"), config).unwrap();
    }
    milestone(&f, 1, "Status: Planned\nDepends-on: beta:TASK-1\n");
    milestone(&f, 2, "Status: Planned\nDepends-on: MILE-1\n");
    milestone(&f, 3, "Status: Planned\nDepends-on: beta:TASK-2\n");
    milestone(&f, 4, "Status: Planned\n");
    task(&f, 1, "Status: Open\n");
    task(&f, 2, "Status: Shipped\n");
    task(&f, 3, "Status: Open\nBlocks: alpha:MILE-4\n");
    for repo in [f.alpha(), f.beta()] {
        common::git(&repo, &["init", "-q"]);
        common::commit_all(&repo, 0);
    }
    f
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn merged(f: &Fixture) -> Value {
    let beta = f.beta();
    let out = run(&f.alpha(), &["roadmap", "--repo", beta.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    json["roadmap"].clone()
}

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect()
}

#[test]
fn a_citation_of_a_loaded_repository_orders_waves_and_the_ready_set_across_both() {
    let f = fixture("order");
    let roadmap = merged(&f);

    // TASK-1 and TASK-3 are open with nothing before them; MILE-1 waits on TASK-1,
    // MILE-2 on MILE-1, MILE-4 on TASK-3 through TASK-3's own `Blocks`.
    // MILE-3's task is Shipped (beta's own success status), so it is ready.
    assert_eq!(
        strings(&roadmap["ready"]),
        ["alpha:MILE-3", "beta:TASK-1", "beta:TASK-3"]
    );
    let waves: Vec<Vec<&str>> = roadmap["waves"]
        .as_array()
        .unwrap()
        .iter()
        .map(strings)
        .collect();
    assert_eq!(
        waves,
        [
            vec!["alpha:MILE-3", "beta:TASK-1", "beta:TASK-3"],
            vec!["alpha:MILE-1", "alpha:MILE-4"],
            vec!["alpha:MILE-2"],
        ]
    );
    let records = &roadmap["records"];
    assert_eq!(records["alpha:MILE-1"]["repository"], "alpha");
    assert_eq!(records["beta:TASK-1"]["repository"], "beta");
    assert_eq!(
        records["alpha:MILE-1"]["blocked_by"],
        serde_json::json!(["beta:TASK-1"])
    );
    assert_eq!(
        records["beta:TASK-1"]["blocks"],
        serde_json::json!(["alpha:MILE-1", "alpha:MILE-2"])
    );
    assert_eq!(
        records["alpha:MILE-4"]["blocked_by"],
        serde_json::json!(["beta:TASK-3"])
    );
    assert_eq!(
        strings(&roadmap["critical_path"]),
        ["beta:TASK-1", "alpha:MILE-1", "alpha:MILE-2"]
    );
    assert!(
        roadmap["notes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["kind"] != "unresolved-claim"),
        "{}",
        roadmap["notes"]
    );
}

#[test]
fn the_json_says_how_many_records_each_repository_was_read_from() {
    let f = fixture("counts");
    let roadmap = merged(&f);
    assert_eq!(
        roadmap["repositories"],
        serde_json::json!([
            {"name": "alpha", "records_examined": 4, "open_work": 4},
            {"name": "beta", "records_examined": 3, "open_work": 2},
        ])
    );
}

#[test]
fn a_cited_repository_that_is_not_read_stays_an_unresolved_note_with_no_edge() {
    let f = fixture("unloaded");
    // Without `--repo` nothing changes: the citation names no record here.
    let out = run(&f.alpha(), &["roadmap"]);
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    let roadmap = &json["roadmap"];
    assert!(roadmap.get("repositories").is_none());
    assert!(roadmap["records"]["MILE-1"].get("repository").is_none());
    assert_eq!(
        roadmap["records"]["MILE-1"]["blocked_by"],
        serde_json::json!([])
    );
    let unresolved: Vec<&str> = roadmap["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "unresolved-claim")
        .map(|n| n["record"].as_str().unwrap())
        .collect();
    assert_eq!(unresolved, ["MILE-1", "MILE-3"]);

    // A third repository the citation names but `--repo` does not read.
    let gamma = fixture("unloaded-gamma");
    milestone(&gamma, 5, "Status: Planned\nDepends-on: gamma:TASK-9\n");
    common::git(&gamma.alpha(), &["add", "-A"]);
    let beta = gamma.beta();
    let out = run(
        &gamma.alpha(),
        &["roadmap", "--repo", beta.to_str().unwrap()],
    );
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    let roadmap = &json["roadmap"];
    assert_eq!(
        roadmap["records"]["alpha:MILE-5"]["blocked_by"],
        serde_json::json!([])
    );
    assert!(roadmap["notes"].as_array().unwrap().iter().any(|n| {
        n["kind"] == "unresolved-claim"
            && n["record"] == "alpha:MILE-5"
            && n["message"].as_str().unwrap().contains("gamma:TASK-9")
    }));
}

#[test]
fn a_citation_of_a_record_the_loaded_repository_lacks_is_a_note_not_an_edge() {
    let f = fixture("missing");
    milestone(&f, 5, "Status: Planned\nDepends-on: beta:TASK-99\n");
    common::git(&f.alpha(), &["add", "-A"]);
    let roadmap = merged(&f);
    assert_eq!(
        roadmap["records"]["alpha:MILE-5"]["blocked_by"],
        serde_json::json!([])
    );
    assert!(roadmap["notes"].as_array().unwrap().iter().any(|n| {
        n["kind"] == "unresolved-claim"
            && n["record"] == "alpha:MILE-5"
            && n["message"]
                .as_str()
                .unwrap()
                .contains("names no record in repository 'beta'")
    }));
}

#[test]
fn a_cited_repository_that_declares_no_roadmap_still_resolves_its_records_observed_failing() {
    let f = fixture("no-pairs");
    let config = BETA_CONFIG.replace("pairs: [sequencing]", "pairs: []");
    std::fs::write(f.beta().join(".urzua/config.yaml"), config).unwrap();
    common::git(&f.beta(), &["add", "-A"]);
    let roadmap = merged(&f);
    assert!(
        !roadmap["notes"].as_array().unwrap().iter().any(|n| {
            n["record"] == "alpha:MILE-1"
                && n["message"]
                    .as_str()
                    .unwrap()
                    .contains("names no record in repository 'beta'")
        }),
        "beta:TASK-1 exists, so the citation resolves: {roadmap}"
    );
    assert_eq!(
        roadmap["records"]["alpha:MILE-1"]["blocked_by"],
        serde_json::json!(["beta:TASK-1"]),
        "{roadmap}"
    );
}

#[test]
fn a_cycle_through_both_repositories_is_reported_and_keeps_its_members_out_of_the_order() {
    let f = fixture("cycle");
    task(&f, 1, "Status: Open\nDepends-on: alpha:MILE-2\n");
    let roadmap = merged(&f);
    assert_eq!(
        roadmap["cycles"],
        serde_json::json!([["alpha:MILE-1", "alpha:MILE-2", "beta:TASK-1"]])
    );
    assert_eq!(roadmap["records"]["beta:TASK-1"]["wave"], Value::Null);
    assert_eq!(strings(&roadmap["ready"]), ["alpha:MILE-3", "beta:TASK-3"]);
}

#[test]
fn a_repository_named_twice_or_two_with_one_name_stops_the_run() {
    let f = fixture("names");
    let beta = f.beta();
    let alpha = f.alpha();
    let out = run(
        &f.alpha(),
        &[
            "roadmap",
            "--repo",
            beta.to_str().unwrap(),
            "--repo",
            beta.to_str().unwrap(),
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("named more than once"));
    let out = run(&f.alpha(), &["roadmap", "--repo", alpha.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");

    let other = fixture("names-other");
    let clash = other.root.join("alpha");
    let out = run(&f.alpha(), &["roadmap", "--repo", clash.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("would collide"));
}

#[test]
fn the_html_page_draws_the_merged_roadmap_and_names_each_repository_read() {
    let f = fixture("html");
    let beta = f.beta();
    let page = f.root.join("page.html");
    let out = run(
        &f.alpha(),
        &[
            "roadmap",
            "--repo",
            beta.to_str().unwrap(),
            "--format",
            "html",
            "--out",
            page.to_str().unwrap(),
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["record_count"], 6);
    let html = std::fs::read_to_string(page).unwrap();
    for id in ["alpha:MILE-1", "beta:TASK-1", "alpha:MILE-2"] {
        assert!(
            html.contains(&format!("<td class=\"id\">{id}</td>")),
            "{id}"
        );
    }
    assert!(html.contains("<code>alpha</code> (4 records read, 4 open)"));
    assert!(html.contains("<code>beta</code> (3 records read, 2 open)"));
}

#[test]
fn the_html_page_shows_a_note_that_names_a_repository_next_to_that_repository() {
    let f = fixture("html-note");
    let config = BETA_CONFIG.replace("pairs: [sequencing]", "pairs: []");
    std::fs::write(f.beta().join(".urzua/config.yaml"), config).unwrap();
    common::git(&f.beta(), &["add", "-A"]);
    let beta = f.beta();
    let page = f.root.join("page.html");
    let out = run(
        &f.alpha(),
        &[
            "roadmap",
            "--repo",
            beta.to_str().unwrap(),
            "--format",
            "html",
            "--out",
            page.to_str().unwrap(),
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let html = std::fs::read_to_string(page).unwrap();
    let entry = |name: &str| {
        let start = html
            .find(&format!("<li class=\"repo\"><code>{name}</code>"))
            .expect("the repository is listed");
        &html[start..start + html[start..].find("</li>").expect("an item ends")]
    };
    let item = entry("beta");
    assert!(
        item.contains("roadmap.pairs names no pair"),
        "the note naming beta sits in beta's own entry: {item}"
    );
    assert!(!entry("alpha").contains("names no pair"));
}

struct Server {
    child: Child,
    port: u16,
}

impl Server {
    fn start(dir: &Path, args: &[&str]) -> Server {
        let mut child = common::urzua()
            .args(["roadmap", "--format", "html", "--serve", "--port", "0"])
            .args(args)
            .current_dir(dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.as_mut().unwrap())
            .read_line(&mut line)
            .unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        Server {
            child,
            port: v["port"].as_u64().unwrap() as u16,
        }
    }

    fn page(&self) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        stream
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut response = String::new();
        let _ = stream.read_to_string(&mut response);
        response.split_once("\r\n\r\n").unwrap().1.to_string()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_server_re_reads_every_repository_on_each_request() {
    let f = fixture("serve");
    let beta = f.beta();
    let server = Server::start(&f.alpha(), &["--repo", beta.to_str().unwrap()]);
    let before = server.page();
    assert!(before.contains("beta:TASK-1") && before.contains("alpha:MILE-1"));
    assert!(
        before.contains("<h3>Wave 2</h3>"),
        "MILE-2 is behind two open records"
    );

    // Finishing the cited task in the other repository frees MILE-1 and MILE-2.
    task(&f, 1, "Status: Shipped\n");
    let after = server.page();
    assert!(!after.contains("<h3>Wave 2</h3>"), "{after}");
    assert!(!after.contains("<td class=\"id\">beta:TASK-1</td>"));
}

#[test]
fn this_repositorys_own_configuration_declares_the_schedule_fields_and_its_roadmap_reports_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let config = urzua_core::config::parse(
        &std::fs::read_to_string(root.join(".urzua/config.yaml")).unwrap(),
    )
    .expect("repository config parses");
    let schedule = config.record_types["milestone"]
        .schedule
        .as_ref()
        .expect("milestone declares schedule");
    assert!(
        schedule.target.is_some() && schedule.estimate.is_some() && schedule.priority.is_some()
    );

    let out = run(&root, &["roadmap"]);
    assert_eq!(out.status.code(), Some(0));
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    let milestone = json["roadmap"]["records"]
        .as_object()
        .unwrap()
        .values()
        .find(|r| r["type"] == "milestone")
        .expect("an open milestone");
    for key in ["target", "estimate", "priority"] {
        assert!(
            milestone.get(key).is_some(),
            "{key} missing from {milestone}"
        );
    }
}
