//! MILE-382: the engine behaves like `tests/lifecycle/Lifecycle.tla`.
//!
//! - Engine runs: generated move sequences are judged by the real engine
//!   (`StatusDecl::allows` and `is_initial`, the agent gate of `urzua harness`
//!   through `harness/gate.rs`, `urzua check`'s delivery judgement and
//!   `narrative-field.stale`, and `urzua fix --apply`), each run is written as a
//!   JSONL trace, and `everystate conform` must accept it.
//! - A run of an engine broken on purpose is rejected at the step it broke.
//! - This repository's revision logs and its `urzua check` and `urzua fix`
//!   reports, read as status-move traces, conform too.
//!
//! Every test here fails when everystate 0.4.5 is not on `PATH`, unless
//! `URZUA_LIFECYCLE_EVERYSTATE=skip` is set, in which case it prints `NOT RUN`.

#[path = "lifecycle/support.rs"]
mod support;

mod common;

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use support::*;
use urzua_core::status_model::StatusDecl;

fn repo_config_text() -> String {
    read(&repo_root().join(".urzua/config.yaml"))
}

fn decls(config: &urzua_core::config::Config) -> BTreeMap<String, StatusDecl> {
    config
        .record_types
        .iter()
        .filter_map(|(t, rt)| {
            rt.status_decl()
                .filter(|d| !d.values.is_empty())
                .map(|d| (t.clone(), d))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Engine runs
// ---------------------------------------------------------------------------

/// The model records `conform.cfg` declares, and the file and id each stands for.
const RECORDS: [(&str, &str, &str); 6] = [
    ("a1", "adr", "ADR-1"),
    ("r1", "rfc", "RFC-1"),
    ("s1", "spec", "SPEC-1"),
    ("m1", "milestone", "MILE-1"),
    ("b1", "bug", "BUG-1"),
    ("c1", "condition", "COND-0001"),
];
const ITEMS: [&str; 2] = ["i1", "i2"];
const ITEM_STATES: [&str; 5] = ["open", "specified", "delivered", "waived", "superseded"];
const HOLDERS: [&str; 2] = ["m1", "b1"];

fn type_of(rec: &str) -> &'static str {
    RECORDS.iter().find(|r| r.0 == rec).expect("model record").1
}

fn id_of(rec: &str) -> &'static str {
    RECORDS.iter().find(|r| r.0 == rec).expect("model record").2
}

/// The fixture's configuration: this repository's declarations of every type
/// that declares statuses, its `authority` with the fixture's type gates added
/// and the `acceptance` guardrail on (`with_fixture_gates`), and the rules whose
/// verdicts the trace records.
fn fixture_config(real: &str) -> String {
    use yaml_serde::{Mapping, Value as Y};
    let k = |s: &str| Y::String(s.to_string());
    let v: Y = yaml_serde::from_str(&with_fixture_gates(real)).expect("config parses as YAML");
    let mut types = Mapping::new();
    for (name, rt) in v["record_types"].as_mapping().expect("record_types") {
        if rt["statuses"]["values"]
            .as_sequence()
            .is_none_or(|s| s.is_empty())
        {
            continue;
        }
        let mut rt = rt.clone();
        // `order: {from: template}` reads templates the fixture does not carry.
        if let Some(sections) = rt.get_mut("sections").and_then(Y::as_mapping_mut) {
            sections.remove("order");
        }
        types.insert(name.clone(), rt);
    }
    // A gate on a type the fixture drops would not load.
    let mut authority = v["authority"].clone();
    if let Some(gates) = authority.get_mut("gates").and_then(Y::as_sequence_mut) {
        gates.retain(|g| g.get("type").is_none_or(|t| types.contains_key(t)));
    }
    let mut rules = Mapping::new();
    for rule in [
        "status.delivery-agreement",
        "narrative-field.stale",
        "embodiment.locator-exists",
    ] {
        rules.insert(k(rule), v["rules"][rule].clone());
    }
    let mut guardrails = Mapping::new();
    guardrails.insert(
        k("acceptance"),
        v["harness"]["guardrails"]["acceptance"].clone(),
    );
    let mut harness = Mapping::new();
    harness.insert(k("adapters"), Y::Sequence(vec![k("claude-code")]));
    harness.insert(k("guardrails"), Y::Mapping(guardrails));
    let mut out = Mapping::new();
    out.insert(k("schema_version"), v["schema_version"].clone());
    out.insert(k("record_types"), Y::Mapping(types));
    out.insert(k("rules"), Y::Mapping(rules));
    out.insert(k("authority"), authority);
    out.insert(k("harness"), Y::Mapping(harness));
    yaml_serde::to_string(&Y::Mapping(out)).expect("serialise the fixture config")
}

/// The state the trace records, mirroring the spec's variables.
#[derive(Clone)]
struct State {
    status: BTreeMap<&'static str, String>,
    items: [String; 2],
    evidence: String,
    blocked: BTreeMap<&'static str, String>,
}

impl State {
    fn new() -> State {
        State {
            status: RECORDS
                .iter()
                .map(|r| (r.0, "absent".to_string()))
                .collect(),
            items: ["open".to_string(), "open".to_string()],
            evidence: "none".to_string(),
            blocked: HOLDERS.iter().map(|h| (*h, "none".to_string())).collect(),
        }
    }
}

/// How the engine is asked whether a move may follow (`StatusDecl::allows`), so
/// a test can break it on purpose.
type Allows = dyn Fn(&StatusDecl, &str, &str, &str) -> bool;

fn real_allows(decl: &StatusDecl, _ty: &str, from: &str, to: &str) -> bool {
    decl.allows(from, to)
}

struct Driver<'a> {
    dir: common::TempDir,
    config: urzua_core::config::Config,
    decls: BTreeMap<String, StatusDecl>,
    gated: BTreeMap<String, Vec<String>>,
    allows: &'a Allows,
    state: State,
    trace: Vec<String>,
    stats: BTreeMap<&'static str, usize>,
}

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

impl<'a> Driver<'a> {
    fn new(allows: &'a Allows) -> Driver<'a> {
        let dir = common::TempDir::new("urzua-lifecycle-engine");
        let text = fixture_config(&repo_config_text());
        let config = urzua_core::config::parse(&text).expect("fixture config loads");
        std::fs::create_dir_all(dir.join(".urzua")).unwrap();
        std::fs::write(dir.join(".urzua/config.yaml"), &text).unwrap();
        for d in ["src", "notes"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        std::fs::write(dir.join("src/lib.rs"), "pub fn delivered() {}\n").unwrap();
        std::fs::write(dir.join("notes/design.md"), "# Design\n").unwrap();
        std::fs::write(dir.join(".gitignore"), ".urzua/cache/\n").unwrap();
        git(&dir, &["init", "-q"]);
        git(&dir, &["config", "user.email", "t@example.com"]);
        git(&dir, &["config", "user.name", "t"]);
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "--no-gpg-sign", "-m", "fixture"]);
        let decls = decls(&config);
        let gated = config_tables(&config)["Gated"].clone();
        let mut driver = Driver {
            dir,
            config,
            decls,
            gated,
            allows,
            state: State::new(),
            trace: Vec::new(),
            stats: BTreeMap::new(),
        };
        let observed = driver.observe(Vec::new());
        driver.trace.push(json!({ "state": observed }).to_string());
        driver
    }

    fn path_of(&self, rec: &str) -> PathBuf {
        let ty = type_of(rec);
        let dir = &self.config.record_types[ty].dir;
        self.dir.join(dir).join(format!("{}-a.md", id_of(rec)))
    }

    fn render(&self, rec: &str, status: &str) -> String {
        let st = &self.state;
        let mut header = format!("---\nStatus: {status}\n");
        if rec == "b1" && st.evidence == "delivered" {
            header.push_str("Realized-by: code:src/lib.rs\n");
        }
        if let Some(target) = st.blocked.get(rec).filter(|t| *t != "none") {
            header.push_str(&format!("Blocked-on: {}\n", id_of(target)));
        }
        let mut body = String::new();
        if rec == "m1" {
            body.push_str("## Done means\n\n");
            for (n, item) in st.items.iter().enumerate() {
                body.push_str(&format!("- Criterion {}.{}\n", n + 1, item_clause(item)));
            }
            body.push('\n');
        }
        format!(
            "{header}---\n# {} — A record\n\n{body}> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-12-01 | Filed. | **structural** |\n",
            id_of(rec)
        )
    }

    fn write_all(&self) {
        for (rec, _, _) in RECORDS {
            let status = &self.state.status[rec];
            if status != "absent" {
                let path = self.path_of(rec);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, self.render(rec, status)).unwrap();
            }
        }
        // Discovery reads the files git tracks.
        git(&self.dir, &["add", "-A"]);
    }

    fn count(&mut self, what: &'static str) {
        *self.stats.entry(what).or_default() += 1;
    }

    /// The agent gate, through `urzua harness hook claude-code edit` with a
    /// Write of the proposed content: allowed when the hook prints nothing or
    /// `allow`.
    fn agent_gate_allows(&self, rec: &str, status: &str) -> bool {
        use std::io::Write;
        use std::sync::atomic::{AtomicUsize, Ordering};
        // The hook judges a repeated payload once (`harness/hook/once.rs`), and an
        // agent never repeats a call id, so each attempt carries its own.
        static CALL: AtomicUsize = AtomicUsize::new(0);
        let call = CALL.fetch_add(1, Ordering::Relaxed);
        let path = self.path_of(rec);
        let payload = json!({
            "session_id": "lifecycle", "tool_use_id": format!("toolu_lifecycle_{call}"), "cwd": self.dir.path(),
            "hook_event_name": "PreToolUse", "tool_name": "Write",
            "tool_input": {"file_path": path, "content": self.render(rec, status)},
        });
        let mut child = common::urzua()
            .args(["harness", "hook", "claude-code", "edit"])
            .env_remove("URZUA_HOOK_OVERRIDE")
            .env("CLAUDE_PROJECT_DIR", self.dir.path())
            .current_dir(&self.dir)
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
        hook_allows(&child.wait_with_output().unwrap())
    }

    /// `urzua check`'s verdicts on the fixture: the delivery variant per
    /// delivery record and the holders `narrative-field.stale` reports.
    fn check(&self) -> (BTreeMap<&'static str, &'static str>, BTreeSet<&'static str>) {
        let out = common::urzua()
            .args(["check"])
            .current_dir(&self.dir)
            .output()
            .unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!("check JSON: {e}: {}", String::from_utf8_lossy(&out.stdout))
        });
        assert!(
            report.get("error").is_none(),
            "check failed to run: {report}"
        );
        let mut verdict: BTreeMap<&str, &str> = [("m1", "none"), ("b1", "none")].into();
        let mut stale = BTreeSet::new();
        for f in report["findings"].as_array().expect("findings") {
            let file = f["file"].as_str().unwrap_or("");
            let Some(rec) = RECORDS
                .iter()
                .map(|r| r.0)
                .find(|r| self.path_of(r).ends_with(file))
            else {
                continue;
            };
            let message = f["message"].as_str().unwrap_or("");
            match f["rule"].as_str() {
                Some("status.delivery-agreement") => {
                    let kind = delivery_kind(message);
                    assert!(
                        verdict[rec] == "none" || verdict[rec] == kind,
                        "two delivery variants on {rec}: {} and {kind}",
                        verdict[rec]
                    );
                    verdict.insert(rec, kind);
                }
                Some("narrative-field.stale") => {
                    stale.insert(rec);
                }
                _ => {}
            }
        }
        (verdict, stale)
    }

    fn observe(&self, last: Vec<Value>) -> Value {
        let (verdict, stale) = self.check();
        let st = &self.state;
        json!({
            "status": st.status,
            "items": {"m1": {"i1": st.items[0], "i2": st.items[1]}},
            "evidence": {"b1": st.evidence},
            "blockedOn": st.blocked,
            "stale": stale,
            "verdict": verdict,
            "last": last,
        })
    }

    fn log(&mut self, action: &str, params: Value, last: Vec<Value>) {
        self.write_all();
        let state = self.observe(last);
        let mut line = json!({ "action": action, "state": state });
        if !params.is_null() {
            line["params"] = params;
        }
        self.trace.push(line.to_string());
    }

    /// An actor attempts to put `rec` at `to`; the engine decides.
    fn attempt(&mut self, rec: &'static str, to: &str, by: &str) -> bool {
        let ty = type_of(rec);
        let from = self.state.status[rec].clone();
        if from == to {
            return false;
        }
        let decl = &self.decls[ty];
        let allowed = if from == "absent" {
            decl.is_initial(to)
        } else {
            (self.allows)(decl, ty, &from, to)
        };
        if !allowed {
            self.count("refused by the transition check");
            return false;
        }
        if by == "agent" {
            let gated = &self.gated[ty];
            let names_gate = gated.iter().any(|g| g == to || *g == from);
            let refused = !self.agent_gate_allows(rec, to);
            assert_eq!(
                refused, names_gate,
                "the agent gate on {rec} {from} -> {to}: refused = {refused}, gated statuses {gated:?}"
            );
            if refused {
                self.count("refused by the agent gate");
                return false;
            }
        }
        self.state.status.insert(rec, to.to_string());
        let mv = json!({"rec": rec, "from": from, "to": to, "by": by});
        if from == "absent" {
            self.count("files");
            self.log("File", json!({"r": rec, "s": to, "by": by}), vec![mv]);
        } else {
            self.count("moves");
            self.log(
                "Edit",
                json!({"r": rec, "f": from, "s": to, "by": by}),
                vec![mv],
            );
        }
        true
    }

    fn read_status(&self, rec: &str) -> String {
        let text = read(&self.path_of(rec));
        text.lines()
            .find_map(|l| l.strip_prefix("Status: "))
            .expect("Status line")
            .trim()
            .to_string()
    }

    /// The modelled fields other than `Status` on disk, which `fix --apply`
    /// must leave as the state has them; `log` rewrites the files from the
    /// state, so a change it made is seen only here.
    fn assert_fields_kept(&self, rec: &str) {
        let text = read(&self.path_of(rec));
        let st = &self.state;
        let field = |name: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(name))
                .map(|v| v.trim().to_string())
        };
        let blocked = st
            .blocked
            .get(rec)
            .filter(|t| *t != "none")
            .map(|t| id_of(t).to_string());
        assert_eq!(
            field("Blocked-on: "),
            blocked,
            "fix --apply changed {rec}'s Blocked-on:\n{text}"
        );
        if rec == "b1" {
            assert_eq!(
                field("Realized-by: "),
                (st.evidence == "delivered").then(|| "code:src/lib.rs".to_string()),
                "fix --apply changed {rec}'s Realized-by:\n{text}"
            );
        }
        if rec == "m1" {
            for (n, item) in st.items.iter().enumerate() {
                let line = format!("- Criterion {}.{}", n + 1, item_clause(item));
                assert!(
                    text.lines().any(|l| l == line),
                    "fix --apply changed {rec}'s item {}:\n{text}",
                    n + 1
                );
            }
        }
    }

    /// `urzua fix --apply` over the fixture; logs a step when it wrote a status.
    fn fix_apply(&mut self) -> bool {
        let out = common::urzua()
            .args([
                "fix",
                "--apply",
                "--force",
                "--by",
                "lifecycle-fixture",
                "--actor",
                "agent",
            ])
            .current_dir(&self.dir)
            .output()
            .unwrap();
        let report: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("fix JSON: {e}: {}", String::from_utf8_lossy(&out.stdout)));
        assert!(report.get("error").is_none(), "fix failed to run: {report}");
        for (rec, _, _) in RECORDS {
            if self.state.status[rec] != "absent" {
                self.assert_fields_kept(rec);
            }
        }
        let mut moves = Vec::new();
        for (rec, _, _) in RECORDS {
            let before = self.state.status[rec].clone();
            if before == "absent" {
                continue;
            }
            let after = self.read_status(rec);
            if after != before {
                moves.push(json!({"rec": rec, "from": before, "to": after, "by": "fix"}));
                self.state.status.insert(rec, after);
            }
        }
        if moves.is_empty() {
            return false;
        }
        self.count("fix --apply writes");
        self.log("FixApply", Value::Null, moves);
        true
    }

    fn fix_twice(&mut self) {
        self.fix_apply();
        if self.fix_apply() {
            self.count("fix --apply second-run writes");
        }
    }

    fn set_item(&mut self, i: usize, v: &str) {
        self.state.items[i] = v.to_string();
        self.count("item changes");
        self.log(
            "SetItem",
            json!({"r": "m1", "i": ITEMS[i], "v": v}),
            Vec::new(),
        );
    }

    fn set_evidence(&mut self, v: &str) {
        self.state.evidence = v.to_string();
        self.count("evidence changes");
        self.log("SetEvidence", json!({"r": "b1", "v": v}), Vec::new());
    }

    fn set_blocked(&mut self, h: &'static str, x: &str) {
        self.state.blocked.insert(h, x.to_string());
        self.count("Blocked-on changes");
        self.log("SetBlockedOn", json!({"h": h, "x": x}), Vec::new());
    }

    fn write_trace(&self, path: &Path) {
        std::fs::write(path, self.trace.join("\n") + "\n").unwrap();
    }
}

fn item_clause(item: &str) -> &'static str {
    match item {
        "open" => "",
        "specified" => " — evidence: spec:notes/design.md",
        "delivered" => " — evidence: code:src/lib.rs",
        "waived" => " — waived: not-applicable -- not needed in this fixture",
        "superseded" => " — waived: superseded-by-decision (ADR-1) -- a decision replaced it",
        other => panic!("item state {other}"),
    }
}

/// The hook's verdict: a successful run that prints nothing, or `allow`.
fn hook_allows(out: &std::process::Output) -> bool {
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "the hook exited {}: stdout {text}\nstderr {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    if text.trim().is_empty() {
        return true;
    }
    let v: Value = serde_json::from_str(text.trim()).unwrap_or_else(|e| panic!("{e}: {text}"));
    let decision = v["hookSpecificOutput"]["permissionDecision"]
        .as_str()
        .unwrap_or("");
    assert!(
        ["allow", "deny", "ask"].contains(&decision),
        "unexpected hook output: {text}"
    );
    decision == "allow"
}

fn delivery_kind(message: &str) -> &'static str {
    if message.contains("is unresolved:") {
        "done-unresolved"
    } else if message.contains("the work reads as delivered") {
        "delivered-not-done"
    } else if message.contains("the work has begun") {
        "partial-not-started"
    } else if message.contains("add the evidence that delivered it") {
        "success-unevidenced"
    } else if message.contains("a decision superseded it; set") {
        "delivered-then-superseded"
    } else if message.contains("which says a decision superseded the delivered work, but not every")
    {
        "superseded-without-supersession"
    } else {
        panic!("a status.delivery-agreement variant the spec does not model: {message}")
    }
}

/// A small deterministic generator, so a failing run can be replayed by seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'x, T>(&mut self, xs: &'x [T]) -> &'x T {
        &xs[self.below(xs.len())]
    }
}

fn generated_run(seed: u64, steps: usize) -> Driver<'static> {
    let mut d = Driver::new(&real_allows);
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..steps {
        match rng.below(10) {
            0..=3 => {
                let rec = rng.pick(&RECORDS).0;
                let values = d.decls[type_of(rec)].values.clone();
                let to = rng.pick(&values).clone();
                let by = if rng.below(2) == 0 {
                    "agent"
                } else {
                    "maintainer"
                };
                d.attempt(rec, &to, by);
            }
            4 => {
                let i = rng.below(2);
                let v = *rng.pick(&ITEM_STATES);
                if d.state.items[i] != v {
                    d.set_item(i, v);
                }
            }
            5 => {
                let v = if d.state.evidence == "none" {
                    "delivered"
                } else {
                    "none"
                };
                d.set_evidence(v);
            }
            6 => {
                let h = *rng.pick(&HOLDERS);
                let mut targets: Vec<&str> =
                    RECORDS.iter().map(|r| r.0).filter(|r| *r != h).collect();
                targets.push("none");
                let x = *rng.pick(&targets);
                if d.state.status[h] != "absent" && d.state.blocked[h] != x {
                    d.set_blocked(h, x);
                }
            }
            _ => d.fix_twice(),
        }
    }
    d
}

/// A scripted run that reaches every kind of step at least once, so the
/// generated runs are never all that is checked.
fn scripted_run() -> Driver<'static> {
    let mut d = Driver::new(&real_allows);
    assert!(d.attempt("a1", "Proposed", "agent"));
    assert!(
        !d.attempt("a1", "Accepted", "agent"),
        "the agent gate let an agent accept an ADR"
    );
    assert!(d.attempt("a1", "Accepted", "maintainer"));
    assert!(d.attempt("r1", "Draft", "agent"));
    assert!(d.attempt("r1", "Discussion", "agent"));
    assert!(d.attempt("r1", "Draft", "agent"));
    assert!(d.attempt("r1", "Rejected", "maintainer"));
    assert!(
        !d.attempt("r1", "Draft", "agent"),
        "the agent gate let an agent leave a gate"
    );
    assert!(d.attempt("r1", "Draft", "maintainer"));
    assert!(d.attempt("m1", "Planned", "agent"));
    d.set_blocked("m1", "a1");
    d.set_item(0, "delivered");
    assert!(d.fix_apply(), "fix wrote nothing for a partial milestone");
    assert!(!d.fix_apply(), "a second fix --apply wrote again");
    d.set_item(1, "waived");
    assert!(d.fix_apply(), "fix wrote nothing for a delivered milestone");
    d.set_item(1, "open");
    assert!(!d.fix_apply(), "fix downgraded a Done milestone");
    d.set_item(0, "superseded");
    for other in ["waived", "delivered", "open"] {
        d.set_item(1, other);
        assert!(!d.fix_apply(), "fix superseded beside a {other} item");
        assert!(d.attempt("m1", "Superseded", "agent"));
        assert!(!d.fix_apply(), "fix moved a Superseded milestone");
        assert!(!d.attempt("m1", "Done", "agent"));
        assert!(d.attempt("m1", "InProgress", "agent"));
        assert!(!d.attempt("m1", "Superseded", "agent"));
        assert!(d.attempt("m1", "Done", "agent"));
    }
    d.set_item(1, "superseded");
    assert!(
        d.fix_apply(),
        "fix wrote nothing for a superseded milestone"
    );
    assert_eq!(d.state.status["m1"], "Superseded");
    assert!(!d.fix_apply(), "a second fix --apply wrote again");
    assert!(d.attempt("b1", "Open", "agent"));
    d.set_evidence("delivered");
    d.set_blocked("b1", "c1");
    assert!(d.attempt("c1", "Open", "agent"));
    assert!(d.attempt("c1", "Dropped", "agent"));
    assert!(
        d.fix_apply(),
        "fix wrote nothing for a bug with delivered evidence"
    );
    assert_eq!(d.state.status["b1"], "Fixed");
    assert!(!d.fix_apply(), "a second fix --apply wrote again");
    assert_eq!(d.state.status["b1"], "Fixed");
    assert!(d.attempt("s1", "Draft", "agent"));
    assert!(
        !d.attempt("s1", "Shipped", "agent"),
        "Draft to Shipped skips a step"
    );
    d
}

fn conform_run(es: &Everystate, name: &str, d: &Driver, out: &Path) -> Run {
    let path = out.join(format!("{name}.jsonl"));
    d.write_trace(&path);
    es.conform(&spec_dir().join("conform.cfg"), &path, &[])
}

/// One engine run: its name, trace, step counts and conform result.
type EngineRun = (String, Vec<String>, BTreeMap<&'static str, usize>, Run);

#[test]
fn lifecycle_engine_runs_conform() {
    let Some(es) = everystate() else { return };
    let out = common::TempDir::new("urzua-lifecycle-traces");
    let mut totals: BTreeMap<&str, usize> = BTreeMap::new();
    let mut kinds: BTreeSet<String> = BTreeSet::new();
    let names: Vec<String> = std::iter::once("scripted".to_string())
        .chain((1..=8u64).map(|seed| format!("seed-{seed}")))
        .collect();
    let runs: Vec<EngineRun> = std::thread::scope(|s| {
        let handles: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(k, name)| {
                let (es, out) = (&es, &out);
                s.spawn(move || {
                    let d = if k == 0 {
                        scripted_run()
                    } else {
                        generated_run(k as u64, 60)
                    };
                    let run = conform_run(es, name, &d, out);
                    (name.clone(), d.trace, d.stats, run)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("engine run"))
            .collect()
    });
    let mut summary = Vec::new();
    for (name, trace, stats, run) in &runs {
        assert_eq!(
            run.code,
            0,
            "engine run {name} does not conform to Lifecycle.tla (exit {}):\n{}\ntrace:\n{}",
            run.code,
            run.stdout,
            trace.join("\n")
        );
        for (k, v) in stats {
            *totals.entry(k).or_default() += v;
        }
        for line in trace {
            let v: Value = serde_json::from_str(line).unwrap();
            let state = &v["state"];
            for kind in state["verdict"].as_object().unwrap().values() {
                if kind != "none" {
                    kinds.insert(kind.as_str().unwrap().to_string());
                    *totals.entry("observed delivery findings").or_default() += 1;
                }
            }
            if !state["stale"].as_array().unwrap().is_empty() {
                *totals.entry("observed stale reports").or_default() += 1;
            }
        }
        summary.push(format!("{name}: {} observations conform", trace.len()));
    }
    assert!(
        totals
            .get("refused by the agent gate")
            .copied()
            .unwrap_or(0)
            >= 2
    );
    assert!(totals.get("fix --apply writes").copied().unwrap_or(0) >= 2);
    assert_eq!(totals.get("fix --apply second-run writes"), None);
    assert!(
        totals
            .get("observed delivery findings")
            .copied()
            .unwrap_or(0)
            >= 3
    );
    assert!(totals.get("observed stale reports").copied().unwrap_or(0) >= 1);
    for kind in [
        "delivered-then-superseded",
        "superseded-without-supersession",
    ] {
        assert!(kinds.contains(kind), "no run observed {kind}: {kinds:?}");
    }
    println!("{}\nsteps: {totals:#?}", summary.join("\n"));
}

/// An engine whose transition check admits a condition's reopening (Met to
/// Open, which SPEC-23 rules out) produces a run the spec rejects at that step.
#[test]
fn lifecycle_broken_engine_trace_is_rejected() {
    let Some(es) = everystate() else { return };
    fn broken(decl: &StatusDecl, ty: &str, from: &str, to: &str) -> bool {
        decl.allows(from, to) || (ty == "condition" && from == "Met" && to == "Open")
    }
    let mut d = Driver::new(&broken);
    assert!(d.attempt("c1", "Open", "maintainer"));
    assert!(d.attempt("c1", "Met", "maintainer"));
    assert!(d.attempt("c1", "Open", "maintainer"));
    let reopen_line = d.trace.len();
    assert!(d.attempt("c1", "Dropped", "maintainer"));
    let out = common::TempDir::new("urzua-lifecycle-broken");
    let run = conform_run(&es, "broken", &d, &out);
    let json = run.json();
    assert_eq!(
        run.code, 20,
        "a broken engine's run conformed:\n{}",
        run.stdout
    );
    assert_eq!(json["failed"]["line"], reopen_line, "{}", run.stdout);
    assert_eq!(json["failed"]["observation"]["params"]["f"], "Met");
    println!("rejected at line {reopen_line}: {}", json["message"]);
}

// ---------------------------------------------------------------------------
// This repository's history and reports
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct RowMove {
    file: String,
    line: usize,
    date: String,
    from: String,
    to: String,
    by_fix: bool,
}

/// The model record a type's history is checked on in `history.cfg`.
fn model_record(ty: &str) -> &'static str {
    RECORDS
        .iter()
        .find(|r| r.1 == ty)
        .expect("type in history.cfg")
        .0
}

struct History {
    /// type -> records, each its moves in date order.
    traces: BTreeMap<String, Vec<Vec<RowMove>>>,
    foreign: usize,
    rows: usize,
}

/// The rows of every record's revision log that state a move of the record's
/// own status: a tool-authored `recomputed` row (stated -> computed), or a row
/// naming `<Status field> X -> Y` / `changed from X to Y`.
fn history(root: &Path, config: &urzua_core::config::Config) -> History {
    let decls = decls(config);
    let mut all: Vec<&String> = decls.values().flat_map(|d| d.values.iter()).collect();
    all.sort_by_key(|s| std::cmp::Reverse(s.len()));
    all.dedup();
    let s = all
        .iter()
        .map(|v| regex::escape(v))
        .collect::<Vec<_>>()
        .join("|");
    let row = regex::Regex::new(r"^> \| (\d{4}-\d\d-\d\d) \|(.*)$").unwrap();
    let mut out = History {
        traces: BTreeMap::new(),
        foreign: 0,
        rows: 0,
    };
    for (ty, decl) in &decls {
        let rt = &config.record_types[ty];
        let field = urzua_core::rules::relation_field_name(
            config,
            ty,
            urzua_core::config::RelationRole::Status,
        );
        let f = regex::escape(field);
        let fix = regex::Regex::new(&format!(
            r"recomputed `{f}`.*?stated `({s})` disagreed with the computed value `({s})`"
        ))
        .unwrap();
        let mv = regex::Regex::new(&format!(
            r"`?{f}`?:?\s+(?:changed\s+|moved\s+)?(?:from\s+)?`?({s})`?\s*(?:->|→|to)\s*`?({s})`?"
        ))
        .unwrap();
        let dir = root.join(&rt.dir);
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{ty} records in {}: {e}", dir.display()))
            .map(|e| e.unwrap().path())
            .collect();
        files.retain(|p| p.extension().is_some_and(|e| e == "md"));
        files.retain(|p| {
            let name = p.file_name().unwrap().to_string_lossy();
            !rt.exclude_files.iter().any(|x| *x == name)
        });
        files.sort();
        for path in files {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .to_string();
            let mut moves = Vec::new();
            for (n, text) in read(&path).lines().enumerate() {
                let Some(c) = row.captures(text) else {
                    continue;
                };
                let (date, body) = (c[1].to_string(), &c[2]);
                let (by_fix, found): (bool, Vec<_>) = match fix.captures(body) {
                    Some(c) => (true, vec![(c[1].to_string(), c[2].to_string())]),
                    None => (
                        false,
                        mv.captures_iter(body)
                            .map(|c| (c[1].to_string(), c[2].to_string()))
                            .collect(),
                    ),
                };
                let mut seen = BTreeSet::new();
                for (from, to) in found {
                    if !seen.insert((from.clone(), to.clone())) {
                        continue;
                    }
                    out.rows += 1;
                    if !decl.declares(&from) || !decl.declares(&to) {
                        out.foreign += 1;
                        continue;
                    }
                    moves.push(RowMove {
                        file: rel.clone(),
                        line: n + 1,
                        date: date.clone(),
                        from,
                        to,
                        by_fix,
                    });
                }
            }
            moves.sort_by(|a, b| a.date.cmp(&b.date));
            if !moves.is_empty() {
                out.traces.entry(ty.clone()).or_default().push(moves);
            }
        }
    }
    out
}

fn reset(rec: &str, status: &str) -> String {
    json!({"action": "Reset", "params": {"r": rec, "s": status}, "state": {"status": {rec: status}}})
        .to_string()
}

fn move_line(rec: &str, m: &RowMove) -> String {
    if m.by_fix {
        json!({"action": "FixApply", "state": {"status": {rec: m.to},
            "last": [{"rec": rec, "from": m.from, "to": m.to, "by": "fix"}]}})
        .to_string()
    } else {
        json!({"action": "Edit", "params": {"r": rec, "f": m.from, "s": m.to},
            "state": {"status": {rec: m.to}}})
        .to_string()
    }
}

/// `history.cfg` narrowed to the one record a type's trace is checked on.
fn history_cfg(ty: &str, dir: &Path) -> PathBuf {
    let base = read(&spec_dir().join("history.cfg"));
    let rec = model_record(ty);
    let sets = [
        ("AdrRecs", "adr"),
        ("RfcRecs", "rfc"),
        ("SpecRecs", "spec"),
        ("MileRecs", "milestone"),
        ("BugRecs", "bug"),
        ("CondRecs", "condition"),
    ];
    let values: Vec<(&str, String)> = sets
        .iter()
        .map(|(c, t)| {
            (
                *c,
                if *t == ty {
                    format!("{{{rec}}}")
                } else {
                    "{}".to_string()
                },
            )
        })
        .collect();
    let constants: Vec<(&str, &str)> = values.iter().map(|(c, v)| (*c, v.as_str())).collect();
    let invariants: Vec<String> = base
        .lines()
        .skip_while(|l| !l.starts_with("INVARIANTS"))
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .map(|l| l.trim().to_string())
        .collect();
    let invariants: Vec<&str> = invariants.iter().map(String::as_str).collect();
    let path = dir.join(format!("history-{ty}.cfg"));
    std::fs::write(&path, cfg_with(&base, &constants, &invariants)).unwrap();
    path
}

/// Conforms a list of record histories on one model record, restarting after
/// each move the spec does not allow; returns those moves with the reason.
fn conform_moves(
    es: &Everystate,
    cfg: &Path,
    rec: &str,
    records: &[Vec<RowMove>],
    dir: &Path,
) -> (usize, Vec<(RowMove, String)>) {
    let mut failures = Vec::new();
    let mut start = (0usize, 0usize);
    let mut runs = 0;
    loop {
        let mut lines = Vec::new();
        let mut origin = Vec::new();
        for (i, moves) in records.iter().enumerate().skip(start.0) {
            let from_j = if i == start.0 { start.1 } else { 0 };
            let mut prev: Option<&str> = None;
            for (j, m) in moves.iter().enumerate().skip(from_j) {
                if m.by_fix || prev != Some(m.from.as_str()) {
                    lines.push(reset(rec, &m.from));
                    origin.push(None);
                }
                lines.push(move_line(rec, m));
                origin.push(Some((i, j)));
                prev = Some(m.to.as_str());
            }
        }
        if lines.is_empty() {
            return (runs, failures);
        }
        let path = dir.join(format!("{rec}-{runs}.jsonl"));
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        runs += 1;
        let run = es.conform(cfg, &path, &[]);
        if run.code == 0 {
            return (runs, failures);
        }
        let json = run.json();
        assert!(
            run.code == 20 || run.code == 12,
            "conform of {} gave exit {}:\n{}\n{}",
            path.display(),
            run.code,
            run.stdout,
            run.stderr
        );
        let line = json["failed"]["line"]
            .as_u64()
            .or_else(|| json["line"].as_u64())
            .unwrap_or_else(|| panic!("no failing line in {}", run.stdout))
            as usize;
        let (i, j) =
            origin[line - 1].unwrap_or_else(|| panic!("a Reset line failed: {}", run.stdout));
        let reason = json["message"].as_str().unwrap_or("").to_string();
        failures.push((records[i][j].clone(), reason));
        start = if j + 1 < records[i].len() {
            (i, j + 1)
        } else {
            (i + 1, 0)
        };
    }
}

/// `tests/lifecycle/transitions-declared.txt`: type -> the date it first
/// declared `transitions`.
fn transitions_declared() -> BTreeMap<String, String> {
    read(&spec_dir().join("transitions-declared.txt"))
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let mut parts = l.split_whitespace();
            (
                parts.next().unwrap().to_string(),
                parts.next().unwrap().to_string(),
            )
        })
        .collect()
}

/// `tests/lifecycle/history-exceptions.txt`: `<file>:<line> <reason>`.
fn exceptions() -> BTreeMap<String, String> {
    read(&spec_dir().join("history-exceptions.txt"))
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (key, reason) = l.split_once(' ').expect("`<file>:<line> <reason>`");
            assert!(!reason.trim().is_empty(), "exception {key} has no reason");
            (key.to_string(), reason.trim().to_string())
        })
        .collect()
}

#[test]
fn lifecycle_revision_log_history_conforms() {
    let Some(es) = everystate() else { return };
    let root = repo_root();
    let config = urzua_core::config::parse(&repo_config_text()).unwrap();
    let h = history(&root, &config);
    let declared = transitions_declared();
    let excepted = exceptions();
    let dir = common::TempDir::new("urzua-lifecycle-history");
    let mut failing = Vec::new();
    let mut before = Vec::new();
    let mut allowed = Vec::new();
    let mut report = Vec::new();
    let mut used_exceptions = BTreeSet::new();
    for (ty, records) in &h.traces {
        let cfg = history_cfg(ty, &dir);
        let moves: usize = records.iter().map(Vec::len).sum();
        let (runs, failures) = conform_moves(&es, &cfg, model_record(ty), records, &dir);
        report.push(format!(
            "{ty}: {} records, {moves} moves, {} conform, {} do not ({runs} conform runs)",
            records.len(),
            moves - failures.len(),
            failures.len()
        ));
        let since = declared
            .get(ty)
            .unwrap_or_else(|| panic!("no transitions date for {ty}"));
        for (m, reason) in failures {
            let key = format!("{}:{}", m.file, m.line);
            let entry = format!("{key} ({}) {} -> {}: {reason}", m.date, m.from, m.to);
            if m.date.as_str() < since.as_str() {
                before.push(entry);
            } else if let Some(why) = excepted.get(&key) {
                used_exceptions.insert(key.clone());
                allowed.push(format!("{entry} [excepted: {why}]"));
            } else {
                failing.push(entry);
            }
        }
    }
    let stale: Vec<_> = excepted
        .keys()
        .filter(|k| !used_exceptions.contains(*k))
        .collect();
    println!(
        "revision-log rows stating a status move: {} ({} name a status outside the record's type and are not its moves)\n{}\nbefore the type declared transitions (reported, not failing):\n  {}\nexcepted:\n  {}",
        h.rows,
        h.foreign,
        report.join("\n"),
        before.join("\n  "),
        allowed.join("\n  ")
    );
    assert!(h.rows > 100, "only {} status rows found", h.rows);
    assert!(
        stale.is_empty(),
        "exceptions that match no non-conforming move: {stale:?}"
    );
    assert!(
        failing.is_empty(),
        "revision-log moves that do not conform to Lifecycle.tla:\n{}",
        failing.join("\n")
    );
}

/// The status repairs this repository's `urzua fix` reports (the stated value
/// and the value it would write), each read as a one-move trace.
#[test]
fn lifecycle_fix_report_repairs_conform() {
    let Some(es) = everystate() else { return };
    let root = repo_root();
    let config = urzua_core::config::parse(&repo_config_text()).unwrap();
    let decls = decls(&config);
    let fix = common::urzua()
        .args(["fix"])
        .current_dir(&root)
        .output()
        .unwrap();
    let fix: Value = serde_json::from_slice(&fix.stdout).expect("fix JSON");
    assert!(fix.get("error").is_none(), "fix did not run: {fix}");
    let examined = fix["population"]["examined"].as_u64().unwrap_or(0);
    let mut moves: BTreeMap<String, Vec<Vec<RowMove>>> = BTreeMap::new();
    for r in fix["repairs"].as_array().into_iter().flatten() {
        let file = r["record"].as_str().unwrap();
        let Some(ty) = decls
            .keys()
            .find(|t| Path::new(file).starts_with(&config.record_types[*t].dir))
        else {
            continue;
        };
        let field = urzua_core::rules::relation_field_name(
            &config,
            ty,
            urzua_core::config::RelationRole::Status,
        );
        if r["field"] != field {
            continue;
        }
        moves.entry(ty.clone()).or_default().push(vec![RowMove {
            file: file.to_string(),
            line: 0,
            date: String::new(),
            from: r["current_value"].as_str().unwrap().to_string(),
            to: r["computed_value"].as_str().unwrap().to_string(),
            by_fix: true,
        }]);
    }
    let repairs: usize = moves.values().map(Vec::len).sum();
    let dir = common::TempDir::new("urzua-lifecycle-reports");
    let mut failing = Vec::new();
    for (ty, records) in &moves {
        let cfg = history_cfg(ty, &dir);
        let (_, failures) = conform_moves(&es, &cfg, model_record(ty), records, &dir);
        for (m, reason) in failures {
            failing.push(format!("{} {} -> {}: {reason}", m.file, m.from, m.to));
        }
    }
    println!(
        "urzua fix examined {examined} records and reports {repairs} status repairs; {} do not conform",
        failing.len()
    );
    assert!(examined > 100, "urzua fix examined only {examined} records");
    assert!(
        failing.is_empty(),
        "report moves that do not conform:\n{}",
        failing.join("\n")
    );
}

/// The history and report checks, observed failing: a person's `Done` to `WontDo`
/// (SPEC-6 allows no such move) and a fix that reopens a `Done` milestone are
/// each reported with their record and row, and the moves around them conform.
#[test]
fn lifecycle_history_check_reports_planted_moves() {
    let Some(es) = everystate() else { return };
    let mv = |line: usize, from: &str, to: &str, by_fix: bool| RowMove {
        file: "docs/milestones/MILE-9-planted.md".to_string(),
        line,
        date: "2026-12-01".to_string(),
        from: from.to_string(),
        to: to.to_string(),
        by_fix,
    };
    let records = vec![
        vec![
            mv(10, "Planned", "InProgress", true),
            mv(11, "InProgress", "Done", false),
            mv(12, "Done", "WontDo", false),
        ],
        vec![
            mv(20, "Planned", "Done", true),
            mv(21, "Done", "InProgress", true),
            mv(22, "InProgress", "Done", true),
        ],
    ];
    let dir = common::TempDir::new("urzua-lifecycle-planted");
    let cfg = history_cfg("milestone", &dir);
    let (_, failures) = conform_moves(&es, &cfg, "m1", &records, &dir);
    let lines: Vec<usize> = failures.iter().map(|(m, _)| m.line).collect();
    assert_eq!(lines, vec![12, 21], "{failures:#?}");
}

/// A hook that exits with a failure and prints nothing has refused, not allowed.
#[cfg(unix)]
#[test]
#[should_panic(expected = "the hook exited")]
fn lifecycle_hook_failure_is_not_an_allow() {
    use std::os::unix::process::ExitStatusExt;
    hook_allows(&std::process::Output {
        status: std::process::ExitStatus::from_raw(2 << 8),
        stdout: Vec::new(),
        stderr: b"refused".to_vec(),
    });
}

/// A configured record directory that cannot be read fails the history check.
#[test]
#[should_panic(expected = "records in")]
fn lifecycle_history_fails_on_an_unreadable_directory() {
    let config = urzua_core::config::parse(&repo_config_text()).unwrap();
    let empty = common::TempDir::new("urzua-lifecycle-no-records");
    history(empty.path(), &config);
}

/// A `fix --apply` that drops a field the trace models is caught before the
/// fixture is rewritten from the state.
#[test]
#[should_panic(expected = "fix --apply changed m1's Blocked-on")]
fn lifecycle_fix_that_drops_a_field_is_caught() {
    let mut d = Driver::new(&real_allows);
    assert!(d.attempt("a1", "Proposed", "maintainer"));
    assert!(d.attempt("m1", "Planned", "maintainer"));
    d.set_blocked("m1", "a1");
    let path = d.path_of("m1");
    let text = read(&path).replace("Blocked-on: ADR-1\n", "");
    std::fs::write(&path, text).unwrap();
    d.fix_apply();
}
