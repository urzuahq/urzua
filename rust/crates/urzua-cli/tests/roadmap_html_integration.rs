//! MILE-410: `urzua roadmap --format html` and `--serve`. The page shows the
//! waves in the roadmap's order, marks a record whose target has passed with
//! the same test `schedule.past-target` applies, escapes every record value, and
//! says so when there is no roadmap; the server answers GET on 127.0.0.1 and
//! refuses a Host it was not told to answer.
//!
//! Verifies: MILE-410

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::Duration;

use serde_json::Value;

fn config(roadmap: &str) -> String {
    format!(
        "schema_version: 2
{roadmap}rules:
  header.required-fields: error
record_types:
  milestone:
    dir: docs/milestones
    prefix: MILE
    required_fields: [Status]
    known_fields: [Target, Estimate, Priority, Track, Depends-on, Blocks]
    pointer_fields: [Depends-on, Blocks]
    narrative_fields: []
    schedule: {{target: Target, estimate: Estimate, priority: Priority, priority_order: [P0, P1]}}
    statuses:
      values: [Planned, Done, WontDo]
      success: [Done]
      failure: [WontDo]
relation_pairs:
  - {{name: sequencing, forward: Depends-on, inverse: Blocks, reciprocity: none, cross_type: true, acyclic: true}}
"
    )
}

const ROADMAP: &str = "roadmap:\n  pairs: [sequencing]\n  group_by: [Track]\n";

fn milestone(dir: &Path, n: u32, header: &str, title: &str) {
    std::fs::write(
        dir.join(format!("docs/milestones/MILE-{n}-m.md")),
        format!("---\n{header}---\n# {n} — {title}\n"),
    )
    .unwrap();
}

/// MILE-1 late and open, MILE-2 late but done, MILE-3 open with a future
/// target, MILE-4 waiting on MILE-1.
fn repo(name: &str, roadmap: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-roadmap-html-{name}"));
    std::fs::create_dir_all(dir.join("docs/milestones")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), config(roadmap)).unwrap();
    milestone(
        &dir,
        1,
        "Status: Planned\nTarget: 2000-01-01\nPriority: P0\nEstimate: 3d\nTrack: alpha\n",
        "Late <script>alert(\"x\")</script> & 'q'",
    );
    milestone(&dir, 2, "Status: Done\nTarget: 2000-01-01\n", "Finished");
    milestone(
        &dir,
        3,
        "Status: Planned\nTarget: 2999-12-31\nPriority: P1\nTrack: beta\n",
        "Future",
    );
    milestone(
        &dir,
        4,
        "Status: Planned\nDepends-on: MILE-1\nTrack: alpha\n",
        "Waiting",
    );
    common::git(&dir, &["init", "-q"]);
    common::commit_all(&dir, 0);
    dir
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn page(dir: &Path, name: &str) -> (String, Value) {
    let out = dir.join(name);
    let output = run(
        dir,
        &[
            "roadmap",
            "--format",
            "html",
            "--out",
            out.to_str().unwrap(),
        ],
    );
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    (std::fs::read_to_string(out).unwrap(), report)
}

fn row<'a>(html: &'a str, id: &str) -> &'a str {
    let start = html
        .find(&format!("<td class=\"id\">{id}</td>"))
        .unwrap_or_else(|| panic!("no row for {id}"));
    let begin = html[..start].rfind("<tr").unwrap();
    &html[begin..begin + html[begin..].find("</tr>").unwrap()]
}

#[test]
fn the_page_lists_waves_in_order_and_marks_only_an_open_record_past_its_target() {
    let dir = repo("waves", ROADMAP);
    let (html, report) = page(&dir, "out.html");
    assert_eq!(report["status"], "ok");
    assert!(report["file"].as_str().unwrap().ends_with("out.html"));
    assert_eq!(report["wave_count"], 2);
    assert_eq!(report["bytes"].as_u64().unwrap() as usize, html.len());
    assert!(html.find("<h3>Wave 0</h3>").unwrap() < html.find("<h3>Wave 1</h3>").unwrap());
    let wave1 = html.find("<h3>Wave 1</h3>").unwrap();
    assert!(html.find("MILE-1</td>").unwrap() < wave1);
    assert!(html.find("MILE-4</td>").unwrap() > wave1);
    assert!(html.contains("<h2>Ready</h2>") && html.contains("<h3>Track: alpha</h3>"));
    assert!(html.contains("<h2>Critical path</h2>") && html.contains("<h2>Blocked</h2>"));

    let late = row(&html, "MILE-1");
    assert!(
        late.contains("past target") && late.contains("2000-01-01"),
        "{late}"
    );
    assert!(late.contains("P0") && late.contains("3d") && late.contains("Planned"));
    assert!(!row(&html, "MILE-3").contains("past target"));
    assert!(!row(&html, "MILE-4").contains("past target"));
    assert_eq!(
        html.matches("past target").count(),
        html.matches("<td class=\"id\">MILE-1</td>").count(),
        "every row of the late record is marked and no other row is"
    );
    assert!(
        !html.contains(">MILE-2<") && !html.contains("MILE-2</td>"),
        "a done record is not open work"
    );
}

#[test]
fn every_record_value_is_escaped_and_the_page_loads_nothing() {
    let dir = repo("escape", ROADMAP);
    let (html, _) = page(&dir, "out.html");
    assert!(!html.contains("<script"), "no script, planted or otherwise");
    assert!(html.contains("&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; &#39;q&#39;"));
    assert!(!html.contains("src=\"http") && !html.contains("href=\"http"));
    assert!(html.contains("default-src 'none'"));
}

#[test]
fn a_repository_with_no_roadmap_pairs_gets_a_page_that_says_so() {
    let dir = repo("none", "");
    let (html, _) = page(&dir, "out.html");
    assert!(
        html.contains("No roadmap") && html.contains("roadmap.pairs"),
        "{html}"
    );
    assert!(
        html.contains("<h2>Notes</h2>") && html.contains("so there is no roadmap"),
        "the note saying why the page is empty is shown: {html}"
    );
    assert!(!html.contains("<h3>Wave"));
}

#[test]
fn json_stays_the_default_and_out_or_serve_need_the_html_format() {
    let dir = repo("json", ROADMAP);
    let out = run(&dir, &["roadmap"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["status"], "ok");
    assert_eq!(v["roadmap"]["waves"][0][0], "MILE-1");
    assert_eq!(v["roadmap"]["waves"][1][0], "MILE-4");
    assert!(v.get("file").is_none());
    let explicit = run(&dir, &["roadmap", "--format", "json"]);
    assert_eq!(explicit.stdout, out.stdout);
    assert!(!dir.join(".urzua/cache/roadmap.html").exists());
    for args in [
        &["roadmap", "--out", "x.html"][..],
        &["roadmap", "--serve"],
        &["roadmap", "--format", "json", "--serve"],
        &["roadmap", "--format", "html", "--serve", "--out", "x.html"],
        &["roadmap", "--format", "html", "--port", "9"],
    ] {
        assert_eq!(run(&dir, args).status.code(), Some(2), "{args:?}");
    }
    let default = run(&dir, &["roadmap", "--format", "html"]);
    assert!(default.status.success());
    assert!(dir.join(".urzua/cache/roadmap.html").exists());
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
        let port = v["port"].as_u64().unwrap() as u16;
        assert_eq!(v["listening"], format!("http://127.0.0.1:{port}/"));
        Server { child, port }
    }

    fn request(&self, raw: &str) -> (String, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        stream.write_all(raw.as_bytes()).unwrap();
        let mut response = String::new();
        let _ = stream.read_to_string(&mut response);
        let (head, body) = response.split_once("\r\n\r\n").unwrap_or((&response, ""));
        (head.to_string(), body.to_string())
    }

    fn get(&self, path: &str, host: &str) -> (String, String) {
        self.request(&format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        ))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_server_answers_get_with_the_page_re_reads_each_request_and_refuses_another_host() {
    let dir = repo("serve", ROADMAP);
    let server = Server::start(&dir, &["--allowed-host", "board.example"]);

    let (head, body) = server.get("/", "board.example");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let lower = head.to_lowercase();
    assert!(lower.contains("content-type: text/html") && lower.contains("cache-control: no-store"));
    assert!(body.contains("<h3>Wave 0</h3>") && body.contains("past target"));

    let (head, body) = server.get("/", "localhost:1234");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("MILE-1"));
    let (head, body) = server.get("/", "evil.example");
    assert!(head.starts_with("HTTP/1.1 403"), "{head}");
    assert_eq!(body, "host not allowed\n");
    assert!(server
        .request("GET / HTTP/1.1\r\n\r\n")
        .0
        .starts_with("HTTP/1.1 403"));

    milestone(
        &dir,
        3,
        "Status: Planned\nTarget: 2999-12-31\n",
        "Renamed between requests",
    );
    assert!(server
        .get("/", "localhost")
        .1
        .contains("Renamed between requests"));

    let (head, stamp) = server.get("/stamp", "localhost");
    assert!(
        head.starts_with("HTTP/1.1 200") && stamp.contains("digest"),
        "{head}"
    );
    for path in ["/check", "/record/MILE-1", "/nope"] {
        assert!(
            server.get(path, "localhost").0.starts_with("HTTP/1.1 404"),
            "{path}"
        );
    }
    let (head, _) =
        server.request("POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 405") && head.contains("Allow: GET"));
}
