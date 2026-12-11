//! MILE-415: `urzua roadmap --ref` and `urzua board --ref` read the records and
//! the configuration at a git revision, not the working tree; under `--serve`
//! each request resolves the revision again; a revision that does not resolve
//! is an error naming it.
//!
//! Verifies: MILE-415

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::Duration;

use serde_json::Value;

const CONFIG: &str = "schema_version: 2
roadmap:
  pairs: [sequencing]
rules:
  header.required-fields: error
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

fn milestone(dir: &Path, n: u32) {
    std::fs::write(
        dir.join(format!("docs/milestones/MILE-{n}-m.md")),
        format!("---\nStatus: Planned\n---\n# {n} — Record {n}\n"),
    )
    .unwrap();
}

fn head(dir: &Path) -> String {
    let out = common::isolated_git()
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// Branch `follow` is at a commit holding MILE-1; HEAD is one commit later
/// with MILE-2; the working tree adds an uncommitted MILE-9 and loses its
/// roadmap configuration. Returns the directory, the first commit and HEAD.
fn repo(name: &str) -> (common::TempDir, String, String) {
    let dir = common::TempDir::new(&format!("urzua-roadmap-ref-{name}"));
    std::fs::create_dir_all(dir.join("docs/milestones")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    common::git(&dir, &["init", "-q"]);
    milestone(&dir, 1);
    common::commit_all(&dir, 1);
    let first = head(&dir);
    common::git(&dir, &["branch", "follow"]);
    milestone(&dir, 2);
    common::commit_all(&dir, 0);
    let second = head(&dir);
    milestone(&dir, 9);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        CONFIG.replace("roadmap:\n  pairs: [sequencing]\n", ""),
    )
    .unwrap();
    (dir, first, second)
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn json(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| panic!("{e}: {output:?}"))
}

#[test]
fn roadmap_ref_reports_the_revision_not_the_working_tree() {
    let (dir, first, second) = repo("json");
    let worktree = json(&run(&dir, &["roadmap"]));
    assert!(worktree.get("read_at").is_none());
    assert!(worktree["roadmap"]["waves"].as_array().unwrap().is_empty());

    let at = json(&run(&dir, &["roadmap", "--ref", "follow"]));
    assert_eq!(at["status"], "ok");
    assert_eq!(at["read_at"]["rev"], "follow");
    assert_eq!(at["read_at"]["commit"], first);
    let text = at["roadmap"].to_string();
    assert!(text.contains("MILE-1"), "{text}");
    assert!(
        !text.contains("MILE-2") && !text.contains("MILE-9"),
        "{text}"
    );

    let head = json(&run(&dir, &["roadmap", "--ref", "HEAD"]));
    assert_eq!(head["read_at"]["commit"], second);
    let text = head["roadmap"].to_string();
    assert!(
        text.contains("MILE-2") && !text.contains("MILE-9"),
        "{text}"
    );
}

#[test]
fn a_revision_that_does_not_resolve_is_an_error_naming_it() {
    let (dir, _, _) = repo("missing");
    for args in [
        &["roadmap", "--ref", "no-such-rev"][..],
        &["roadmap", "--format", "html", "--ref", "no-such-rev"],
        &["board", "--ref", "no-such-rev"],
    ] {
        let out = run(&dir, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("no-such-rev"), "{args:?}: {text}");
    }
    let out = run(&dir, &["roadmap", "--ref", "follow", "--repo", "."]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn a_config_file_cannot_be_given_with_ref() {
    let (dir, _, _) = repo("config-flag");
    let mut failures = Vec::new();
    for args in [
        &[
            "roadmap",
            "--ref",
            "follow",
            "--config",
            ".urzua/config.yaml",
        ][..],
        &["board", "--ref", "follow", "--config", ".urzua/config.yaml"],
        &[
            "board",
            "--serve",
            "--port",
            "0",
            "--ref",
            "follow",
            "--config",
            ".urzua/config.yaml",
        ],
    ] {
        let out = run(&dir, args);
        let text = String::from_utf8_lossy(&out.stdout);
        if out.status.code() != Some(2) || !text.contains("--config") {
            failures.push(format!("{args:?}: {:?} {text}", out.status.code()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_revision_without_a_config_names_the_revision() {
    let dir = common::TempDir::new("urzua-roadmap-ref-no-config");
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    common::git(&dir, &["init", "-q"]);
    std::fs::write(dir.join("docs/a.md"), "a\n").unwrap();
    common::commit_all(&dir, 1);
    let out = run(&dir, &["roadmap", "--ref", "HEAD"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("revision HEAD has no .urzua/config.yaml"),
        "{text}"
    );
    assert!(!text.contains("/tree/"), "{text}");
}

#[test]
fn board_and_the_roadmap_page_written_at_a_revision_hold_its_records() {
    let (dir, first, _) = repo("files");
    let board = dir.join("board.html");
    let out = json(&run(
        &dir,
        &["board", "--ref", "follow", "--out", board.to_str().unwrap()],
    ));
    assert_eq!(out["read_at"]["commit"], first);
    assert_eq!(out["record_count"], 1);
    let html = std::fs::read_to_string(&board).unwrap();
    assert!(html.contains("MILE-1") && !html.contains("MILE-2") && !html.contains("MILE-9"));

    let page = dir.join("roadmap.html");
    let out = json(&run(
        &dir,
        &[
            "roadmap",
            "--format",
            "html",
            "--ref",
            "follow",
            "--out",
            page.to_str().unwrap(),
        ],
    ));
    assert_eq!(out["read_at"]["commit"], first);
    let html = std::fs::read_to_string(&page).unwrap();
    assert!(html.contains("MILE-1") && !html.contains("MILE-2") && !html.contains("MILE-9"));
}

struct Server {
    child: Child,
    port: u16,
}

impl Server {
    fn start(dir: &Path, args: &[&str]) -> Server {
        let mut child = common::urzua()
            .args(args)
            .args(["--serve", "--port", "0", "--ref", "follow"])
            .current_dir(dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.as_mut().unwrap())
            .read_line(&mut line)
            .unwrap();
        let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert_eq!(v["read_at"]["rev"], "follow");
        Server {
            port: v["port"].as_u64().unwrap() as u16,
            child,
        }
    }

    fn get(&self, path: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        stream
            .write_all(
                format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .unwrap();
        let mut response = String::new();
        let _ = stream.read_to_string(&mut response);
        response
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn moves_between_requests(dir: &Path, second: &str, server: &Server) {
    let before = server.get("/");
    assert!(before.contains("MILE-1"), "{before}");
    assert!(!before.contains("MILE-2") && !before.contains("MILE-9"));
    let stamp_before = server.get("/stamp");

    common::git(dir, &["branch", "-f", "follow", second]);
    let after = server.get("/");
    assert!(after.contains("MILE-2"), "{after}");
    assert!(!after.contains("MILE-9"));
    assert_ne!(
        stamp_before.rsplit("\r\n\r\n").next(),
        server.get("/stamp").rsplit("\r\n\r\n").next()
    );
}

#[test]
fn a_served_roadmap_resolves_the_revision_again_on_every_request() {
    let (dir, _, second) = repo("serve-roadmap");
    let server = Server::start(&dir, &["roadmap", "--format", "html"]);
    moves_between_requests(&dir, &second, &server);
}

#[test]
fn a_served_board_answers_check_at_the_revision() {
    let (dir, _, _) = repo("serve-check");
    std::fs::write(
        dir.join("docs/milestones/MILE-1-m.md"),
        "---\nDepends-on: MILE-1\n---\n# 1 — Record 1\n",
    )
    .unwrap();
    let worktree = run(&dir, &["check", "docs/"]);
    assert_ne!(worktree.status.code(), Some(0), "{worktree:?}");
    let server = Server::start(&dir, &["board"]);
    let response = server.get("/check");
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let body = response.rsplit("\r\n\r\n").next().unwrap();
    assert!(body.starts_with("urzua check: ok"), "{body}");
}

#[test]
fn a_served_board_resolves_the_revision_again_on_every_request() {
    let (dir, _, second) = repo("serve-board");
    let server = Server::start(&dir, &["board"]);
    assert!(server.get("/record/MILE-1").contains("Record 1"));
    assert!(server.get("/record/MILE-9").starts_with("HTTP/1.1 404"));
    moves_between_requests(&dir, &second, &server);
}
