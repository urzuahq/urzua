//! An edit entry handed over to agent-harness-kit is a known state of the
//! harness, recognised from the entry as that program prints it: its call, urzua's
//! own command as the fallback and the time for both. Anything else is drift.
//! The fixtures are real output (fixtures/harness/kit-entry/README.md).
//! Needs `git`.

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

const RELEASED: &str = include_str!("fixtures/harness/kit-entry/0.2.0.json");
const WATCHER: &str = include_str!("fixtures/harness/kit-entry/with-watcher.json");
const SETTINGS: &str = ".claude/settings.json";
const LOCK: &str = ".urzua/harness.lock";
const OWNED: &str = ".claude/commands/done.md";
const STEP: &str = "agent-harness-kit settings claude-code";
const EDIT: &str = "PreToolUse|Write|Edit|MultiEdit|NotebookEdit|mcp__.*|edit";

fn config(limits: &str) -> String {
    format!("schema_version: 2\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: []\nharness:\n  adapters: [claude-code]\n{limits}  instructions_file: AGENTS.md\n  guardrails:\n    editor-hook: {{enabled: true}}\n    session-start: {{enabled: true}}\n")
}

/// A repository with urzua's harness installed.
fn installed(name: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-handover-{name}"));
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), config("")).unwrap();
    let ok = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&*dir)
        .status()
        .unwrap();
    assert!(ok.success());
    let (code, v) = harness(&dir, &["install"]);
    assert_eq!(code, 0, "{v}");
    dir
}

fn urzua(dir: &Path, args: &[&str], stdin: &str) -> (i32, Value) {
    let mut child = common::urzua()
        .args(args)
        .current_dir(dir)
        .env("CLAUDE_PROJECT_DIR", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let out = child.wait_with_output().unwrap();
    let v = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    (out.status.code().unwrap(), v)
}

fn harness(dir: &Path, args: &[&str]) -> (i32, Value) {
    urzua(dir, &[&["harness"], args].concat(), "")
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

/// Puts what the kit printed into the settings, its edit hook in the place of
/// urzua's and any other entry beside them, with `change` made to the edit hook.
/// The file is edited as text: the lock's hashes depend on the members' order.
fn hand_over(dir: &Path, printed: &str, change: impl Fn(&mut Value)) {
    let printed: Value = serde_json::from_str(printed).unwrap();
    let text = read(dir, SETTINGS);
    let installed: Value = serde_json::from_str(&text).unwrap();
    let command = installed["hooks"]["PreToolUse"][0]["hooks"][0]["command"].to_string();
    let urzuas = format!(
        "{{\n            \"type\": \"command\",\n            \"command\": {command},\n            \"timeout\": 120\n          }}"
    );
    assert!(text.contains(&urzuas), "{text}");
    let mut kits = printed["hooks"]["PreToolUse"][0]["hooks"][0].clone();
    change(&mut kits);
    let mut text = text.replace(&urzuas, &kits.to_string());
    if let Some(start) = printed["hooks"].get("SessionStart") {
        let list = "\"SessionStart\": [";
        assert!(text.contains(list), "{text}");
        text = text.replace(list, &format!("{list}{},", start[0]));
    }
    std::fs::write(dir.join(SETTINGS), text).unwrap();
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn edit_item(v: &Value) -> &Value {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["key"] == EDIT)
        .unwrap_or_else(|| panic!("no edit entry: {v}"))
}

fn assert_handed_over(v: &Value) {
    let item = edit_item(v);
    assert_eq!(item["state"], "handed-over", "{v}");
    let detail = item["detail"].as_str().unwrap();
    assert!(detail.contains("agent-harness-kit decides"), "{detail}");
}

/// What doctor warns of and session-start names about the installed entries.
fn complaints(dir: &Path) -> (Vec<String>, Vec<String>) {
    let (_, doctor) = urzua(dir, &["doctor"], "");
    let warned = doctor["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["check"] == "harness-installed" && c["status"] != "ok")
        .map(|c| c["message"].to_string())
        .collect();
    let request = json!({"event": "session-start", "cwd": dir.to_string_lossy()}).to_string();
    let (_, start) = urzua(dir, &["harness", "run", "session-start"], &request);
    let named = start["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["check"] == "hook-entry")
        .map(|f| f["message"].to_string())
        .collect();
    (warned, named)
}

#[test]
fn the_entry_the_kit_prints_is_known_to_every_command_and_left_alone() {
    for (name, printed) in [("released", RELEASED), ("watcher", WATCHER)] {
        let dir = installed(name);
        let lock = read(&dir, LOCK);
        hand_over(&dir, printed, |_| {});
        let (code, v) = harness(&dir, &["install"]);
        assert_eq!(code, 0, "{v}");
        let settings = read(&dir, SETTINGS);

        let (code, v) = harness(&dir, &["status"]);
        assert_eq!((code, &v["status"]), (0, &json!("ok")), "{v}");
        assert_handed_over(&v);
        assert_eq!(complaints(&dir), (vec![], vec![]), "{name}");

        for args in [&["install"][..], &["update"], &["update", "--force"]] {
            std::fs::remove_file(dir.join(OWNED)).unwrap();
            let (code, v) = harness(&dir, args);
            assert_eq!((code, &v["status"]), (0, &json!("ok")), "{args:?}: {v}");
            assert_handed_over(&v);
            assert!(dir.join(OWNED).exists(), "{args:?} still does the rest");
            assert_eq!(read(&dir, SETTINGS), settings, "{name} {args:?}");
            assert_eq!(read(&dir, LOCK), lock, "{name} {args:?}");
        }
    }
}

#[test]
fn an_entry_that_calls_the_kit_and_lacks_what_urzua_relies_on_is_drift_with_the_next_step() {
    type Change = fn(&mut Value);
    fn replace(h: &mut Value, from: &str, to: &str) {
        let text = h["command"].as_str().unwrap().to_string();
        assert!(text.contains(from), "{from}");
        h["command"] = json!(text.replace(from, to));
    }
    let cases: [(&str, Change, &str); 8] = [
        (
            "older-fallback",
            |h| replace(h, "Install or upgrade urzua", "Install urzua"),
            "fallback",
        ),
        (
            "weakened-fallback",
            |h| replace(h, "exit 0; }", "exit 0; } || true"),
            "fallback",
        ),
        ("short", |h| h["timeout"] = json!(239), "timeout"),
        ("long", |h| h["timeout"] = json!(241), "timeout"),
        (
            "no-timeout",
            |h| {
                h.as_object_mut().unwrap().remove("timeout");
            },
            "timeout",
        ),
        (
            "shadow",
            |h| {
                replace(
                    h,
                    "kit hook claude-code edit",
                    "kit hook claude-code edit --shadow /dev/null",
                )
            },
            "knows",
        ),
        ("async", |h| h["async"] = json!(true), "nothing else"),
        (
            "other-type",
            |h| h["type"] = json!("prompt"),
            "nothing else",
        ),
    ];
    for (name, change, why) in cases {
        let dir = installed(name);
        hand_over(&dir, RELEASED, change);
        let settings = read(&dir, SETTINGS);

        for (args, code, status, state) in [
            ("status", 1, "drift", "modified"),
            ("install", 2, "not-run", "modified"),
            ("update", 1, "drift", "kept-modified"),
        ] {
            let (got, v) = harness(&dir, &[args]);
            assert_eq!((got, &v["status"]), (code, &json!(status)), "{name}: {v}");
            assert_eq!(edit_item(&v)["state"], state, "{name} {args}: {v}");
            let text = v.to_string();
            assert!(
                text.contains(STEP) && text.contains(why),
                "{name} {args}: {v}"
            );
        }
        assert_eq!(parsed(&read(&dir, SETTINGS)), parsed(&settings), "{name}");
        let (doctor, start) = complaints(&dir);
        for said in [doctor, start] {
            assert_eq!(said.len(), 1, "{name}: {said:?}");
            assert!(said[0].contains(STEP) && said[0].contains(why), "{said:?}");
            assert!(!said[0].contains("harness update"), "{said:?}");
        }
    }
}

/// Every state the edit entry gets when its command is each of `commands`, in turn.
fn assert_each_is_drift(name: &str, printed: &str, commands: &[String]) {
    let dir = installed(name);
    let installed = read(&dir, SETTINGS);
    for command in commands {
        std::fs::write(dir.join(SETTINGS), &installed).unwrap();
        hand_over(&dir, printed, |h| h["command"] = json!(command));
        let (code, v) = harness(&dir, &["status"]);
        assert_eq!((code, &v["status"]), (1, &json!("drift")), "{command}");
        assert_eq!(edit_item(&v)["state"], "modified", "{command}");
        let detail = edit_item(&v)["detail"].as_str().unwrap();
        assert!(detail.contains("or update urzua"), "{detail}");
    }
}

fn command_of(printed: &str) -> String {
    let v: Value = serde_json::from_str(printed).unwrap();
    v["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The kit's part of the printed command, and urzua's fallback after it.
fn halves(printed: &str) -> (String, String) {
    let command = command_of(printed);
    let at = command.find("| { if command -v urzua").unwrap();
    (command[..at].to_string(), command[at..].to_string())
}

#[test]
fn text_that_can_let_an_edit_through_unjudged_is_drift_in_every_known_form() {
    const CALL: &str = "agent-harness-kit hook claude-code edit";
    for (name, printed) in [("near-released", RELEASED), ("near-watcher", WATCHER)] {
        let (kit, fallback) = halves(printed);
        let whole = format!("{kit}{fallback}");
        let read_input = r"ahk_in=$(\cat)";
        assert!(kit.contains(read_input) && kit.contains(CALL));
        let near = [
            format!("exit 0; {whole}"),
            format!("[ -n \"$NOPE\" ] || exit 0; {whole}"),
            format!("exit 0; # {CALL}\n{fallback}"),
            format!("exit 0; # {CALL} {fallback}"),
            format!("false && echo '{CALL}' {fallback}"),
            format!("if false; then {CALL}; fi {fallback}"),
            format!("# {whole}"),
            format!("printf '{{}}'; exit 0; {CALL} {fallback}"),
            format!("agent-harness-kit() {{ echo '{{}}'; }}; {whole}"),
            whole.replace(read_input, "ahk_in='{}'"),
            format!("PATH=/tmp; {whole}"),
            whole.replace(CALL, &format!("/tmp/{CALL}")),
            whole.replace(CALL, &format!("{CALL}-foo")),
            whole.replace(CALL, &format!("{CALL} --shadow /dev/null")),
            format!(" {whole}"),
        ];
        assert_each_is_drift(name, printed, &near);
    }
}

#[test]
fn one_changed_character_of_the_kits_text_is_drift_in_every_known_form() {
    for (name, printed) in [("char-released", RELEASED), ("char-watcher", WATCHER)] {
        let (kit, fallback) = halves(printed);
        let changed: Vec<String> = (0..kit.len())
            .step_by(7)
            // Another digit of the seconds is still a number the kit may print.
            .filter(|&i| {
                !kit[..i].ends_with("-lt ")
                    && !kit[i..].starts_with("10 ]")
                    && !kit[i..].starts_with("0 ]")
            })
            .map(|i| format!("{}~{}{fallback}", &kit[..i], &kit[i + 1..]))
            .filter(|c| c.contains("agent-harness-kit"))
            .collect();
        assert!(changed.len() > 40, "{}", changed.len());
        assert_each_is_drift(name, printed, &changed);
    }
}

#[test]
fn a_member_of_the_entry_written_twice_is_drift() {
    for (member, second) in [
        ("command", json!("exit 0")),
        ("timeout", json!(1)),
        ("type", json!("prompt")),
    ] {
        let dir = installed(&format!("twice-{member}"));
        hand_over(&dir, RELEASED, |_| {});
        let text = read(&dir, SETTINGS);
        let entry = "\"type\":\"command\"}";
        assert_eq!(text.matches(entry).count(), 1, "{text}");
        let twice = format!("\"type\":\"command\",\"{member}\":{second}}}");
        std::fs::write(dir.join(SETTINGS), text.replace(entry, &twice)).unwrap();
        let (code, v) = harness(&dir, &["status"]);
        assert_eq!((code, &v["status"]), (1, &json!("drift")), "{member}: {v}");
        assert_eq!(edit_item(&v)["state"], "modified", "{member}: {v}");
    }
}

#[test]
fn the_seconds_of_the_watcher_are_a_whole_number_below_the_time_of_urzuas_hook() {
    let command = command_of(WATCHER);
    let with = |n: &str| {
        assert!(command.contains("-lt 110 ]"));
        command.replace("-lt 110 ]", &format!("-lt {n} ]"))
    };
    let bad = [
        "120",
        "240",
        "-1",
        "+5",
        "1.5",
        "",
        "x",
        "$N",
        "5 ] || exit 0; [ 1 -lt 5",
    ]
    .map(with);
    assert_each_is_drift("seconds", WATCHER, &bad);
    let dir = installed("seconds-good");
    hand_over(&dir, WATCHER, |h| h["command"] = json!(with("119")));
    let (code, v) = harness(&dir, &["status"]);
    assert_eq!(code, 0, "{v}");
    assert_handed_over(&v);
}

#[test]
fn a_call_of_the_kit_without_urzuas_fallback_is_drift() {
    let dir = installed("bare");
    hand_over(&dir, RELEASED, |h| {
        h["command"] = json!("agent-harness-kit hook claude-code edit")
    });
    let (code, v) = harness(&dir, &["status"]);
    assert_eq!((code, &v["status"]), (1, &json!("drift")), "{v}");
    assert_eq!(edit_item(&v)["state"], "missing", "{v}");
    let (doctor, start) = complaints(&dir);
    assert_eq!((doctor.len(), start.len()), (1, 1), "{doctor:?} {start:?}");
}

#[test]
fn the_entry_needs_twice_the_time_the_configuration_gives_the_hook() {
    let dir = installed("limit");
    hand_over(&dir, RELEASED, |_| {});
    let limits = "  limits: {hook_timeout_seconds: 200}\n";
    std::fs::write(dir.join(".urzua/config.yaml"), config(limits)).unwrap();
    let (code, v) = harness(&dir, &["status"]);
    assert_eq!(code, 1, "{v}");
    assert!(
        edit_item(&v)["detail"]
            .as_str()
            .unwrap()
            .contains("timeout"),
        "{v}"
    );

    let text = read(&dir, SETTINGS).replace("\"timeout\":240", "\"timeout\":400");
    std::fs::write(dir.join(SETTINGS), text).unwrap();
    let (_, v) = harness(&dir, &["status"]);
    assert_eq!(edit_item(&v)["state"], "out-of-date", "the lock is: {v}");
    let (code, v) = harness(&dir, &["update"]);
    assert_eq!(code, 0, "{v}");
    let (code, v) = harness(&dir, &["status"]);
    assert_eq!(code, 0, "{v}");
    assert_handed_over(&v);
}

#[test]
fn uninstall_takes_out_urzuas_entries_and_leaves_the_kits() {
    let dir = installed("uninstall");
    hand_over(&dir, WATCHER, |_| {});
    let (code, v) = harness(&dir, &["uninstall"]);
    assert_eq!((code, &v["status"]), (0, &json!("ok")), "{v}");
    assert_handed_over(&v);
    let detail = edit_item(&v)["detail"].to_string();
    assert!(detail.contains("left in place") && detail.contains("by hand"));
    let left: Value = serde_json::from_str(&read(&dir, SETTINGS)).unwrap();
    let printed: Value = serde_json::from_str(WATCHER).unwrap();
    assert_eq!(left, printed);
    assert!(!dir.join(LOCK).exists() && !dir.join(OWNED).exists());
}
