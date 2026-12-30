//! `urzua judge` (`MILE-431`): one judge query on stdin, one judge report on
//! stdout, with the verdict the editor hook's own path gives. Real git
//! repositories and the real binary.

mod common;

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

const CONFIG: &str = "schema_version: 2\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    known_fields: [\"Accepted-on\"]\n    statuses:\n      values: [Proposed, Accepted, Rejected]\n      require:\n        - {when: [\"Accepted\"], fields: [\"Accepted-on\"]}\nrules:\n  date.field-valid:\n    level: error\n    date_fields: [\"Accepted-on\"]\n  diff.decider-required: error\nharness:\n  adapters: [claude-code]\n  guardrails:\n    editor-hook: {enabled: true}\n    acceptance: {enabled: true@MODE}\n    protected-paths: {enabled: true}\nauthority:\n  deciders:\n    maintainers: {logins: [Alice]}\n  gates:\n    - {type: adr, to: [Accepted, Rejected], by: maintainers}\n    - {paths: [\".urzua/config.yaml\"], by: maintainers}\n";

const PROPOSED: &str = "---\nStatus: Proposed\n---\n# ADR-1: A title\n\nprose\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-11-01 | Drafted. | **substantive** |\n";

const ADR: &str = "docs/adr/ADR-1-a.md";

fn repo(name: &str, mode: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-judge-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.email", "t@example.com"]);
    common::git(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join(".gitignore"), ".urzua/cache/\n").unwrap();
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        CONFIG.replace("@MODE", mode),
    )
    .unwrap();
    std::fs::write(dir.join(ADR), PROPOSED).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn head(dir: &Path) -> String {
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn status_porcelain(dir: &Path) -> String {
    let out = Command::new("git")
        .args([
            "status",
            "--porcelain",
            "--ignored",
            "--untracked-files=all",
        ])
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

fn b64(bytes: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn query(base: Value, person: Value, path: &str, content: &str) -> Value {
    json!({
        "schema": 1, "query": "judge", "base": base, "person": person,
        "paths": [{"path": path, "content": b64(content.as_bytes())}],
    })
}

fn run_judge_with(mut cmd: Command, dir: &Path, input: &str) -> (Value, i32) {
    cmd.arg("judge").current_dir(dir);
    run_with_stdin(cmd, input)
}

fn run_with_stdin(mut cmd: Command, input: &str) -> (Value, i32) {
    use std::io::Write;
    let mut child = cmd
        .env_remove("URZUA_HOOK_OVERRIDE")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let report = serde_json::from_str(text.trim()).unwrap_or_else(|e| panic!("{e}: {text}"));
    (report, out.status.code().unwrap())
}

fn judge(dir: &Path, q: &Value) -> (Value, i32) {
    run_judge_with(common::urzua(), dir, &q.to_string())
}

fn accepted() -> String {
    PROPOSED.replace(
        "Status: Proposed",
        "Status: Accepted\nAccepted-on: 2026-12-01",
    )
}

fn body_edit() -> String {
    PROPOSED.replace("prose", "prose, reworded")
}

/// RFC-7 section 2's reader rules a schema cannot state: the exit code and
/// `blocking` agree with `kind`, `bound` names each path sent once with the
/// sha256 of the bytes sent, `base` and `person` are echoed, and `whom`, `why`
/// and `reasons` are empty or not as the `kind` requires.
fn assert_readable(report: &Value, code: i32, q: &Value) {
    let v = &report["verdict"];
    let kind = v["kind"].as_str().unwrap();
    assert_eq!(v["schema"], 1, "{report}");
    assert_eq!(code == 0, kind == "allow", "{report}");
    assert_eq!(report["blocking"], json!(kind != "allow"), "{report}");
    assert_eq!(v["base"], q["base"], "{report}");
    assert_eq!(v["person"], q["person"], "{report}");
    let sent: Vec<(String, String)> = q["paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let bytes = decode(p["content"].as_str().unwrap());
            (
                p["path"].as_str().unwrap().to_string(),
                urzua_io::sha256_hex_of_bytes(&bytes),
            )
        })
        .collect();
    let bound: Vec<(String, String)> = v["bound"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            (
                b["path"].as_str().unwrap().to_string(),
                b["sha256"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(bound, sent, "{report}");
    let empty = |k: &str| v[k].as_array().unwrap().is_empty();
    match kind {
        "allow" => assert!(
            empty("whom") && empty("why") && empty("reasons"),
            "{report}"
        ),
        "ask" => assert!(
            !empty("whom") && !empty("why") && empty("reasons") && v["person"].is_string(),
            "{report}"
        ),
        "refuse" => assert!(
            empty("whom") && empty("why") && !empty("reasons"),
            "{report}"
        ),
        other => panic!("unknown kind {other}: {report}"),
    }
    assert!(report["harness_verdict"]["verdict"].is_string(), "{report}");
    assert_eq!(report["examined"]["paths"], json!(sent.len()), "{report}");
}

fn decode(text: &str) -> Vec<u8> {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bits = 0u32;
    let mut n = 0;
    let mut out = Vec::new();
    for c in text.bytes().filter(|c| *c != b'=') {
        bits = (bits << 6) | A.iter().position(|a| *a == c).unwrap() as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}

fn needs_finding(report: &Value) -> Option<&Value> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule"] == "status.decider-group-needed")
}

#[test]
fn an_edit_nothing_blocks_is_allowed_and_exits_zero() {
    let dir = repo("allow", "");
    let q = query(Value::Null, Value::Null, ADR, &body_edit());
    let (report, code) = judge(&dir, &q);
    assert_eq!(code, 0, "{report}");
    assert_eq!(report["verdict"]["kind"], "allow", "{report}");
    assert_eq!(report["harness_verdict"]["verdict"], "allow", "{report}");
    assert_readable(&report, code, &q);
}

#[test]
fn a_gated_move_is_refused_with_the_needs_finding() {
    let dir = repo("refuse", "");
    let q = query(Value::Null, json!("Alice"), ADR, &accepted());
    let (report, code) = judge(&dir, &q);
    assert_eq!(code, 1, "{report}");
    assert_eq!(report["verdict"]["kind"], "refuse", "{report}");
    assert_eq!(report["status"], "fail", "{report}");
    assert_eq!(report["harness_verdict"]["verdict"], "block", "{report}");
    assert_readable(&report, code, &q);
    let needs = &needs_finding(&report).unwrap_or_else(|| panic!("{report}"))["needs"];
    assert_eq!(needs["group"], "maintainers", "{report}");
    assert_eq!(needs["logins"], json!(["Alice"]), "{report}");
    assert_eq!(needs["resolved_at"], json!(head(&dir)), "{report}");
}

#[test]
fn a_gated_move_under_in_session_ask_asks_the_person_named() {
    let dir = repo("ask", ", in_session: ask");
    let gh = common::gh_login_dir("Alice");
    let mut q = query(Value::Null, json!("Alice"), ADR, &accepted());
    q["ask"] = json!({"available": true, "why_not": ""});
    let (report, code) = run_judge_with(common::urzua_as(&gh), &dir, &q.to_string());
    assert_eq!(code, 1, "{report}");
    assert_eq!(report["verdict"]["kind"], "ask", "{report}");
    assert_eq!(report["harness_verdict"]["verdict"], "ask", "{report}");
    assert_eq!(
        report["verdict"]["whom"],
        json!([{"group": "maintainers", "source": "urzua"}]),
        "{report}"
    );
    assert_readable(&report, code, &q);

    let mut nobody = q.clone();
    nobody["person"] = Value::Null;
    let (report, code) = run_judge_with(common::urzua_as(&gh), &dir, &nobody.to_string());
    assert_eq!(report["verdict"]["kind"], "refuse", "{report}");
    assert_readable(&report, code, &nobody);

    let mut outsider = q.clone();
    outsider["person"] = json!("mallory");
    let (report, code) = run_judge_with(common::urzua_as(&gh), &dir, &outsider.to_string());
    assert_eq!(report["verdict"]["kind"], "refuse", "{report}");
    assert_readable(&report, code, &outsider);
}

fn assert_not_run(report: &Value, code: i32, kind: &str) {
    assert_eq!(code, 2, "{report}");
    assert_eq!(report["status"], "not-run", "{report}");
    assert_eq!(report["error_kinds"], json!([kind]), "{report}");
    assert!(report.get("verdict").is_none(), "{report}");
}

#[test]
fn bad_input_and_an_unloadable_config_are_not_run() {
    let dir = repo("not-run", "");
    let good = query(Value::Null, Value::Null, ADR, &body_edit());
    let mut cases: Vec<String> = vec!["not json".to_string(), String::new()];
    let mut policy = good.clone();
    policy["query"] = json!("policy");
    let mut twice = good.clone();
    twice["paths"] = json!([good["paths"][0], good["paths"][0]]);
    let mut unknown = good.clone();
    unknown["conform_unknown_key"] = json!(true);
    let mut short_base = good.clone();
    short_base["base"] = json!("HEAD");
    let mut no_base = good.clone();
    no_base.as_object_mut().unwrap().remove("base");
    let mut not_b64 = good.clone();
    not_b64["paths"][0]["content"] = json!("@@@");
    let mut escapes = good.clone();
    escapes["paths"][0]["path"] = json!("../outside.md");
    let mut question = good.clone();
    question["ask"] = json!({"available": false, "question": true});
    for q in [
        policy, twice, unknown, short_base, no_base, not_b64, escapes, question,
    ] {
        cases.push(q.to_string());
    }
    for input in &cases {
        let (report, code) = run_judge_with(common::urzua(), &dir, input);
        assert_not_run(&report, code, "usage");
    }

    std::fs::write(
        dir.join(".urzua/config.yaml"),
        "schema_version: [not, a, number\n",
    )
    .unwrap();
    let (report, code) = judge(&dir, &good);
    assert_not_run(&report, code, "config");
}

#[test]
fn base_null_judges_the_work_tree() {
    let dir = repo("work-tree", "");
    std::fs::write(dir.join(ADR), accepted()).unwrap();
    let proposed = accepted().replace("prose", "prose, reworded");
    let q = query(Value::Null, Value::Null, ADR, &proposed);
    let (report, code) = judge(&dir, &q);
    assert_eq!(report["verdict"]["kind"], "allow", "{report}");
    assert_eq!(report["verdict"]["base"], Value::Null, "{report}");
    assert_readable(&report, code, &q);
}

#[test]
fn a_full_sha_base_judges_against_that_commit() {
    let dir = repo("at-sha", "");
    let sha = head(&dir);
    std::fs::write(dir.join(ADR), accepted()).unwrap();
    let proposed = accepted().replace("prose", "prose, reworded");
    let q = query(json!(sha), Value::Null, ADR, &proposed);
    let (report, code) = judge(&dir, &q);
    assert_eq!(report["verdict"]["kind"], "refuse", "{report}");
    assert_eq!(report["verdict"]["base"], json!(sha), "{report}");
    assert_readable(&report, code, &q);
    assert_eq!(
        needs_finding(&report).unwrap_or_else(|| panic!("{report}"))["needs"]["resolved_at"],
        json!(sha),
        "{report}"
    );

    let mut missing = q.clone();
    missing["base"] = json!("0".repeat(40));
    let (report, code) = judge(&dir, &missing);
    assert_not_run(&report, code, "usage");
}

#[test]
fn an_override_is_refused_and_nothing_is_written() {
    let dir = repo("override", "");
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        format!(
            "{}override_log: docs/override-log.md\n",
            CONFIG.replace("@MODE", "")
        ),
    )
    .unwrap();
    common::git(&dir, &["commit", "-qam", "log"]);
    let before = status_porcelain(&dir);
    let invalid = PROPOSED.replace("Status: Proposed", "Status: Proposed\nAccepted-on: someday");
    let mut q = query(Value::Null, Value::Null, ADR, &invalid);
    q["override"] = json!({"name": "Alice", "reason": "planted"});
    let (report, code) = judge(&dir, &q);
    assert_not_run(&report, code, "usage");
    assert!(
        report["error"].as_str().unwrap().contains("override"),
        "{report}"
    );

    let plain = query(Value::Null, Value::Null, ADR, &invalid);
    let mut cmd = common::urzua();
    cmd.env("URZUA_HOOK_REASON", "planted");
    let (report, code) = {
        use std::io::Write;
        let mut child = cmd
            .arg("judge")
            .env("URZUA_HOOK_OVERRIDE", "Alice")
            .current_dir(&dir)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(plain.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        (
            serde_json::from_slice::<Value>(&out.stdout).unwrap(),
            out.status.code().unwrap(),
        )
    };
    assert_not_run(&report, code, "usage");
    assert_eq!(status_porcelain(&dir), before);
    assert!(!dir.join("docs/override-log.md").exists());
}

fn harness_run_edit(dir: &Path, path: &str, content: &str) -> Value {
    use std::io::Write;
    let request = json!({
        "event": "edit", "tool": "Write", "paths": [dir.join(path)],
        "content": content, "actor": "agent", "cwd": dir,
    });
    let mut child = common::urzua()
        .args(["harness", "run", "edit"])
        .env_remove("URZUA_HOOK_OVERRIDE")
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let mut v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v.as_object_mut().unwrap().remove("schema_version");
    v
}

fn assert_parity(dir: &Path, path: &str, content: &str) -> String {
    let expected = harness_run_edit(dir, path, content);
    let (report, _) = judge(dir, &query(Value::Null, Value::Null, path, content));
    assert_eq!(report["harness_verdict"], expected, "{path}");
    expected["verdict"].as_str().unwrap().to_string()
}

#[test]
fn judge_and_harness_run_edit_give_the_same_verdict() {
    let dir = repo("parity", "");
    let invalid = PROPOSED.replace("Status: Proposed", "Status: Proposed\nAccepted-on: someday");
    let config = std::fs::read_to_string(dir.join(".urzua/config.yaml")).unwrap();
    std::fs::write(dir.join("notes.md"), "plain\n").unwrap();
    let kinds: Vec<String> = [
        (ADR, body_edit()),
        (ADR, accepted()),
        (ADR, invalid),
        (".urzua/config.yaml", config),
        ("notes.md", "plain, edited\n".to_string()),
        ("docs/adr/ADR-2-new.md", PROPOSED.replace("ADR-1", "ADR-2")),
    ]
    .iter()
    .map(|(p, c)| assert_parity(&dir, p, c))
    .collect();
    assert_eq!(
        kinds,
        ["allow", "block", "block", "block", "not-governed", "allow"],
        "every verdict the editor hook gives is covered"
    );
}

/// The same parity over this repository's own corpus, read only: an unchanged
/// record, a body edit of one, its configuration (reported, not refused, at
/// edit time under `refuse_at_edit`) and a release workflow, which is refused.
#[test]
fn judge_and_harness_run_edit_agree_on_this_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let root = root.canonicalize().unwrap();
    if !root.join(".urzua/config.yaml").exists() || !root.join(".git").exists() {
        eprintln!("skipped: not run from a checkout of this repository");
        return;
    }
    let spec = "docs/specs/SPEC-24-the-harness-request-verdict-and-adapter-layout.md";
    let text = std::fs::read_to_string(root.join(spec)).unwrap();
    let config = std::fs::read_to_string(root.join(".urzua/config.yaml")).unwrap();
    let workflow = ".github/workflows/publish-release.yml";
    let checks = std::fs::read_to_string(root.join(workflow)).unwrap();
    assert_parity(&root, spec, &text);
    assert_parity(&root, spec, &format!("{text}\nA trailing line.\n"));
    assert_parity(&root, ".urzua/config.yaml", &config);
    assert_eq!(assert_parity(&root, workflow, &checks), "block");
}

/// `urzua harness run edit` with the adapter's `ask`, run by `cmd`.
fn harness_run_edit_as(
    mut cmd: Command,
    dir: &Path,
    path: &str,
    content: &str,
    ask: Option<&Value>,
) -> Value {
    use std::io::Write;
    let mut request = json!({
        "event": "edit", "tool": "Write", "paths": [dir.join(path)],
        "content": content, "actor": "agent", "cwd": dir,
    });
    if let Some(a) = ask {
        request["ask"] = a.clone();
    }
    let mut child = cmd
        .args(["harness", "run", "edit"])
        .env_remove("URZUA_HOOK_OVERRIDE")
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let mut v: Value = serde_json::from_slice(&out.stdout).unwrap();
    v.as_object_mut().unwrap().remove("schema_version");
    v
}

/// The SPEC-24 verdict `harness run edit` gives, and the judge report for the
/// same edit with `base`, `person` and `ask`; both run with `gh` answering
/// `login`.
fn both(
    dir: &Path,
    (base, person, ask): (Value, Value, Option<Value>),
    path: &str,
    content: &str,
    login: &str,
) -> (Value, Value) {
    let gh = common::gh_login_dir(login);
    let expected = harness_run_edit_as(common::urzua_as(&gh), dir, path, content, ask.as_ref());
    let mut q = query(base, person, path, content);
    if let Some(a) = ask {
        q["ask"] = a;
    }
    let (report, code) = run_judge_with(common::urzua_as(&gh), dir, &q.to_string());
    assert_readable(&report, code, &q);
    (expected, report)
}

/// Review of #869, finding 1: a link in the work tree is the file it reaches,
/// whatever `base` names. A symlink and a hard link to the protected
/// configuration, and a symlink to a record moved into a gated status, are
/// refused with a commit `base` exactly as with `null`, and as the editor hook
/// blocks them.
#[test]
fn a_link_in_the_work_tree_is_judged_as_the_file_it_reaches_at_any_base() {
    let dir = repo("links", "");
    let sha = head(&dir);
    std::os::unix::fs::symlink(".urzua/config.yaml", dir.join("link.yml")).unwrap();
    std::fs::hard_link(dir.join(".urzua/config.yaml"), dir.join("hard.yml")).unwrap();
    std::os::unix::fs::symlink(ADR, dir.join("n2.md")).unwrap();
    let config = std::fs::read_to_string(dir.join(".urzua/config.yaml")).unwrap();
    for (path, content) in [
        ("link.yml", config.clone()),
        ("hard.yml", config),
        ("n2.md", accepted()),
    ] {
        for base in [Value::Null, json!(sha)] {
            let (expected, report) = both(
                &dir,
                (base.clone(), Value::Null, None),
                path,
                &content,
                "nobody",
            );
            assert_eq!(expected["verdict"], "block", "{path}: {expected}");
            assert_eq!(
                report["verdict"]["kind"], "refuse",
                "{path} at {base}: {report}"
            );
        }
    }
}

/// Review of #869, finding 2: `urzua judge` judges an agent's edit; a caller
/// cannot switch the agent gates off by saying it is a person.
#[test]
fn an_actor_other_than_agent_is_not_run() {
    let dir = repo("actor", "");
    for actor in [json!("human"), json!("person"), json!(null)] {
        let mut q = query(Value::Null, Value::Null, ADR, &accepted());
        q["actor"] = actor;
        let (report, code) = judge(&dir, &q);
        assert_not_run(&report, code, "usage");
    }
    let mut agent = query(Value::Null, Value::Null, ADR, &accepted());
    agent["actor"] = json!("agent");
    let (report, _) = judge(&dir, &agent);
    assert_eq!(report["verdict"]["kind"], "refuse", "{report}");
}

/// Review of #869, finding 3: parity with `harness run edit` with a person,
/// with `ask.available` true and false under `in_session: ask`, and with a
/// commit base on a clean tree.
#[test]
fn judge_and_harness_run_edit_agree_with_a_person_an_ask_and_a_sha_base() {
    let dir = repo("parity-ask", ", in_session: ask");
    let sha = head(&dir);
    let invalid = PROPOSED.replace("Status: Proposed", "Status: Proposed\nAccepted-on: someday");
    let config = std::fs::read_to_string(dir.join(".urzua/config.yaml")).unwrap();
    let yes = json!({"available": true, "why_not": ""});
    let no = json!({"available": false, "why_not": "the host shows no prompt here"});
    let mut seen = Vec::new();
    for base in [Value::Null, json!(sha)] {
        for ask in [None, Some(yes.clone()), Some(no.clone())] {
            for (path, content) in [
                (ADR, body_edit()),
                (ADR, accepted()),
                (ADR, invalid.clone()),
                (".urzua/config.yaml", config.clone()),
            ] {
                let (expected, report) = both(
                    &dir,
                    (base.clone(), json!("Alice"), ask.clone()),
                    path,
                    &content,
                    "Alice",
                );
                assert_eq!(
                    report["harness_verdict"], expected,
                    "{path} at {base} with ask {ask:?}"
                );
                seen.push(expected["verdict"].as_str().unwrap().to_string());
            }
        }
    }
    assert!(seen.iter().any(|v| v == "ask"), "{seen:?}");
    assert!(seen.iter().any(|v| v == "block"), "{seen:?}");
    assert!(seen.iter().any(|v| v == "allow"), "{seen:?}");
}

/// Review of #869, finding 5: base64 with non-canonical padding bits is refused.
#[test]
fn non_canonical_base64_is_not_run() {
    let dir = repo("b64", "");
    let mut q = query(Value::Null, Value::Null, ADR, "M");
    q["paths"][0]["content"] = json!("TR==");
    let (report, code) = judge(&dir, &q);
    assert_not_run(&report, code, "usage");
}

/// The arguments of every git process `run` starts, one line each: the binary
/// finds a `git` that notes them first on its PATH, then runs the real one.
#[cfg(unix)]
fn git_runs(dir: &Path, run: impl FnOnce(Command)) -> Vec<String> {
    use std::os::unix::fs::PermissionsExt;
    let bin = common::TempDir::new("urzua-judge-git");
    let (shim, log) = (bin.join("git"), bin.join("log"));
    let path = std::env::var_os("PATH").unwrap();
    let real = std::env::split_paths(&path)
        .map(|d| d.join("git"))
        .find(|g| g.is_file())
        .unwrap();
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >>'{}'\nexec '{}' \"$@\"\n",
        log.display(),
        real.display()
    );
    std::fs::write(&shim, script).unwrap();
    std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
    let dirs = std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&path));
    let mut cmd = common::urzua();
    cmd.env("PATH", std::env::join_paths(dirs).unwrap())
        .current_dir(dir);
    run(cmd);
    let text = std::fs::read_to_string(&log).unwrap();
    text.lines().map(str::to_string).collect()
}

/// How often a check of a proposal ran, and how often a corpus was loaded, each
/// read from the git process that step starts once.
#[cfg(unix)]
fn checks_and_loads(runs: &[String]) -> (usize, usize) {
    let of = |tail: &str| runs.iter().filter(|r| r.ends_with(tail)).count();
    (of("rev-parse --git-common-dir"), of("ls-files -s -z"))
}

#[cfg(unix)]
fn judge_counted(dir: &Path, q: &Value) -> (Value, (usize, usize)) {
    let mut report = Value::Null;
    let runs = git_runs(dir, |cmd| {
        report = run_judge_with(cmd, dir, &q.to_string()).0;
    });
    (report, checks_and_loads(&runs))
}

/// `MILE-445`: the check the verdict is made from also gives the findings.
/// Runs are counted, not timed; `check --stdin-path`, one run by definition,
/// shows that the count is one per run.
#[test]
#[cfg(unix)]
fn one_plain_record_edit_is_checked_once() {
    let dir = repo("once", "");
    let alone = git_runs(&dir, |mut cmd| {
        cmd.args(["check", "--stdin-path", ADR]);
        let (_, code) = run_with_stdin(cmd, &body_edit());
        assert_eq!(code, 0);
    });
    assert_eq!(checks_and_loads(&alone), (1, 1), "{alone:#?}");

    let (report, counted) =
        judge_counted(&dir, &query(json!(null), json!(null), ADR, &body_edit()));
    assert_eq!(report["verdict"]["kind"], "allow", "{report}");
    assert_eq!(report["examined"]["records"], 1, "{report}");
    assert_eq!(counted, (1, 1));
}

/// A refused edit is checked as proposed and as it is now, over one loaded
/// corpus, and a path no type governs loads the corpus once.
#[test]
#[cfg(unix)]
fn a_refused_edit_is_checked_twice_over_one_loaded_corpus() {
    let dir = repo("refused-once", "");
    let bad = PROPOSED.replace("Status: Proposed", "Status: Proposed\nAccepted-on: never");
    let (report, counted) = judge_counted(&dir, &query(json!(null), json!(null), ADR, &bad));
    assert_eq!(report["verdict"]["kind"], "refuse", "{report}");
    assert_eq!(counted, (2, 1));

    let (report, counted) = judge_counted(&dir, &query(json!(null), json!(null), "a.md", "x\n"));
    assert_eq!(report["examined"]["records"], 0, "{report}");
    assert_eq!(counted, (0, 1));
}

/// Where the two checks are asked different things, both run: under a commit
/// `base` the findings name the commit, and through a link the verdict judges
/// the file the write reaches.
#[test]
#[cfg(unix)]
fn a_check_asked_something_else_is_a_run_of_its_own() {
    let dir = repo("own-run", "");
    let base = json!(head(&dir));
    let (report, (checks, _)) = judge_counted(&dir, &query(base, json!(null), ADR, &body_edit()));
    assert_eq!(report["verdict"]["kind"], "allow", "{report}");
    assert_eq!(checks, 2);

    let config = std::fs::read_to_string(dir.join(".urzua/config.yaml")).unwrap();
    let off = config.replace(
        "rules:\n",
        "rules:\n  identity.record-symlink-escapes: off\n",
    );
    std::fs::write(dir.join(".urzua/config.yaml"), off).unwrap();
    let link = "docs/adr/ADR-9-link.md";
    std::os::unix::fs::symlink("ADR-1-a.md", dir.join(link)).unwrap();
    let (report, (checks, _)) =
        judge_counted(&dir, &query(json!(null), json!(null), link, &body_edit()));
    assert_eq!(report["examined"]["records"], 1, "{report}");
    assert_eq!(checks, 2);
}

/// Two paths of one query that reach one record are each judged by their own
/// text: the check kept for the first never answers for the second.
#[test]
#[cfg(unix)]
fn two_paths_that_reach_one_record_are_each_judged_by_their_own_text() {
    let dir = repo("one-record", "");
    std::os::unix::fs::symlink(ADR, dir.join("link.md")).unwrap();
    let bad = PROPOSED.replace("Status: Proposed", "Status: Proposed\nAccepted-on: never");
    let alone = query(json!(null), json!(null), ADR, &body_edit());
    let mut both = query(json!(null), json!(null), "link.md", &bad);
    both["paths"]
        .as_array_mut()
        .unwrap()
        .push(alone["paths"][0].clone());

    let (report, _) = judge(&dir, &both);
    assert_eq!(
        report["verdict"]["reasons"][0]["path"], "link.md",
        "{report}"
    );
    let (expected, _) = judge(&dir, &alone);
    assert_eq!(expected["verdict"]["kind"], "allow", "{expected}");
    assert_eq!(report["findings"], expected["findings"], "{report}");
}
