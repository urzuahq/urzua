//! `urzua judge` (`MILE-431`, `ADR-109`): the judge query of the agent CLI
//! contract's RFC-7 on stdin, its judge report on stdout. The verdict of each
//! path is the editor hook's own (`judge_edit`, as `urzua harness run edit`
//! gives it), and the findings are `check --stdin-path` (with `--at <base>` for
//! a commit base), so the two cannot drift. Where the verdict was made from the
//! very check the findings need, that check's report gives both. Read-only: the
//! override and the question route, the two parts of the editor hook that write,
//! are refused.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use serde::Serialize;
use serde_json::{json, Map, Value};
use urzua_core::report::{
    is_full_commit, CheckReport, CouldNotRun, DetailValue, Failure, FailureKind, Finding, Needs,
    Notice, NoticeSeverity, Report,
};
use urzua_core::rules::RULE_STATUS_DECIDER_GROUP_NEEDED;

use super::super::gate;
use super::checks::{Proposal, ProposalChecks};
use super::{judge_edit, Request, Verdict};
use crate::commands::check::{execute, CheckArgs};

/// The keys a judge query may carry: RFC-7's, then urzua's own from `SPEC-24`.
const KEYS: &[&str] = &["schema", "query", "base", "person", "paths", "actor", "ask"];

struct Query {
    base: Option<String>,
    person: Option<String>,
    paths: Vec<(String, Vec<u8>)>,
    actor: Option<String>,
    ask: Option<Value>,
}

#[derive(Serialize, Clone)]
struct Cause {
    rule: String,
    path: Option<String>,
    message: String,
}

#[derive(Serialize)]
struct Whom {
    group: String,
    source: &'static str,
}

#[derive(Serialize)]
struct Bound {
    path: String,
    sha256: String,
}

#[derive(Serialize)]
struct JudgeVerdict {
    schema: u8,
    kind: &'static str,
    bound: Vec<Bound>,
    base: Option<String>,
    person: Option<String>,
    whom: Vec<Whom>,
    why: Vec<Cause>,
    reasons: Vec<Cause>,
}

#[derive(Serialize)]
struct JudgeReport {
    status: &'static str,
    blocking: bool,
    findings: Vec<Value>,
    examined: BTreeMap<&'static str, usize>,
    notices: Vec<Notice>,
    verdict: JudgeVerdict,
    /// The `SPEC-24` verdict of the path that decided the call.
    harness_verdict: Value,
}

impl Report for JudgeReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(u8::from(self.blocking))
    }
}

type Refusal = (FailureKind, String);

fn usage(message: impl Into<String>) -> Refusal {
    (
        FailureKind::Usage,
        format!("urzua judge: {}", message.into()),
    )
}

pub fn run_judge(config: Option<PathBuf>) -> ExitCode {
    match judge(config) {
        Ok(report) => crate::emit(&report),
        Err((kind, message)) => crate::emit(&CouldNotRun::new(kind, message)),
    }
}

fn judge(config: Option<PathBuf>) -> Result<JudgeReport, Refusal> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| usage(format!("could not read the query from stdin: {e}")))?;
    let query = parse(&input)?;
    if std::env::var("URZUA_HOOK_OVERRIDE").is_ok_and(|n| !n.trim().is_empty()) {
        return Err(usage("URZUA_HOOK_OVERRIDE is set; urzua judge is read-only and judges no override, which a person makes through `urzua harness run edit`"));
    }
    if query.base.is_some() && config.is_some() {
        return Err(usage(
            "a commit base reads the configuration from that commit: it cannot be combined with --config",
        ));
    }
    let repo_root = crate::discovery::find_repo_root(&[])
        .map_err(|e| (FailureKind::Environment, format!("urzua judge: {e}")))?;
    let checkout = match &query.base {
        Some(base) => {
            let commit = urzua_io::resolve_commit(&repo_root, base)
                .ok()
                .filter(|c| c == base)
                .ok_or_else(|| {
                    usage(format!("base '{base}' names no commit in this repository"))
                })?;
            Some(
                urzua_io::CommitCheckout::add(&repo_root, &commit)
                    .map_err(|e| (FailureKind::Environment, format!("urzua judge: {e}")))?,
            )
        }
        None => None,
    };
    let judging_root = checkout
        .as_ref()
        .map_or_else(|| repo_root.clone(), |c| c.path().to_path_buf());
    let ws = crate::session::Workspace::open(&[judging_root.clone()], config.clone())
        .map_err(|e| (FailureKind::Config, format!("urzua judge: {}", e.message)))?;
    let here = std::env::current_dir().ok();
    let roots = Roots {
        work_tree: &repo_root,
        judging: &judging_root,
        policy: &ws.config,
    };
    let report = judge_paths(config, &query, &roots);
    if let Some(here) = here {
        let _ = std::env::set_current_dir(here);
    }
    report
}

/// Where a call is judged: the work tree the write lands in, the tree whose
/// configuration and records judge it (a checkout of a commit `base`, else
/// the work tree), and that tree's configuration.
struct Roots<'a> {
    work_tree: &'a Path,
    judging: &'a Path,
    policy: &'a urzua_core::config::Config,
}

/// The editor hook's verdict on writing `text` to `rel`. With a commit `base`
/// the file the write reaches is found in the work tree, as the hook finds it
/// (the path as written, as its symlinks resolve, and each protected or gated
/// file it is hard-linked to), and each of those paths is judged in the
/// checkout of `base`; the strictest verdict stands.
fn verdict_for(
    config: Option<PathBuf>,
    query: &Query,
    roots: &Roots<'_>,
    rel: &str,
    text: &str,
    checks: &ProposalChecks,
) -> Result<Verdict, Refusal> {
    let judge_at = |alias: &Path| -> Result<Verdict, Refusal> {
        let _ = std::env::set_current_dir(roots.judging);
        let mut v = judge_edit(
            config.clone(),
            Request {
                checks: checks.clone(),
                ..request(query, &roots.judging.join(alias), text)?
            },
        );
        if let Some(p) = v.path.as_deref() {
            if let Ok(inside) = Path::new(p).strip_prefix(roots.judging) {
                v.path = Some(roots.work_tree.join(inside).to_string_lossy().to_string());
            }
        }
        Ok(v)
    };
    if roots.judging == roots.work_tree {
        return judge_at(Path::new(rel));
    }
    let abs = roots.work_tree.join(rel);
    let mut aliases = vec![PathBuf::from(rel)];
    let mut entries = gate::protected_entries(roots.policy);
    entries.extend(gate::engine_owned(roots.policy.override_log.as_deref()));
    let found = super::resolved_rel(roots.work_tree, &abs)
        .into_iter()
        .chain(gate::hardlink_aliases(
            roots.work_tree,
            &abs,
            &entries,
            &gate::gated_record_dirs(roots.policy),
        ));
    for alias in found {
        if !aliases.contains(&alias) {
            aliases.push(alias);
        }
    }
    let strictness = |v: &Verdict| match v.verdict {
        "block" => 2,
        "allow" | "allow-with-warnings" | "not-governed" | "allow-unjudged" => 0,
        _ => 1,
    };
    let mut decided: Option<Verdict> = None;
    for alias in &aliases {
        let v = judge_at(alias)?;
        if decided
            .as_ref()
            .is_none_or(|d| strictness(&v) > strictness(d))
        {
            decided = Some(v);
        }
    }
    Ok(decided.expect("the path as written is always judged"))
}

fn judge_paths(
    config: Option<PathBuf>,
    query: &Query,
    roots: &Roots<'_>,
) -> Result<JudgeReport, Refusal> {
    let repo_root = roots.work_tree;
    let mut findings = Vec::new();
    let mut notices = Vec::new();
    let mut records = 0;
    let mut judged: Vec<(Kind, Vec<Cause>, Vec<String>, Value)> = Vec::new();
    for (rel, bytes) in &query.paths {
        let text = String::from_utf8(bytes.clone())
            .map_err(|_| usage(format!("the content of '{rel}' is not UTF-8")))?;
        let checks = ProposalChecks::default();
        let verdict = verdict_for(config.clone(), query, roots, rel, &text, &checks)?;
        let _ = std::env::set_current_dir(repo_root);
        let report = proposed_check(config.clone(), query, repo_root, (rel, text), &checks);
        let mine = proposed_findings(report, rel, &mut notices);
        if mine.is_some() {
            records += 1;
        }
        let mine = mine.unwrap_or_default();
        judged.push(kind_of(&verdict, rel, query.person.as_deref(), &mine));
        findings.extend(mine);
    }
    let rank = |k: &Kind| match k {
        Kind::Allow => 0,
        Kind::Ask => 1,
        Kind::Refuse => 2,
    };
    let worst = judged.iter().map(|j| rank(&j.0)).max().unwrap_or(0);
    let deciding = judged
        .iter()
        .find(|j| rank(&j.0) == worst)
        .map(|j| j.3.clone())
        .unwrap_or(Value::Null);
    let (kind, whom, why, reasons) = match worst {
        0 => ("allow", Vec::new(), Vec::new(), Vec::new()),
        1 => {
            let mut groups: Vec<String> = Vec::new();
            for g in judged.iter().flat_map(|j| j.2.iter()) {
                if !groups.contains(g) {
                    groups.push(g.clone());
                }
            }
            let whom = groups
                .into_iter()
                .map(|group| Whom {
                    group,
                    source: "urzua",
                })
                .collect();
            let why = judged.iter().flat_map(|j| j.1.clone()).collect();
            ("ask", whom, why, Vec::new())
        }
        _ => {
            let reasons = judged
                .iter()
                .filter(|j| matches!(j.0, Kind::Refuse))
                .flat_map(|j| j.1.clone())
                .collect();
            ("refuse", Vec::new(), Vec::new(), reasons)
        }
    };
    let blocking = kind != "allow";
    Ok(JudgeReport {
        status: match (blocking, findings.is_empty()) {
            (true, _) => "fail",
            (false, true) => "ok",
            (false, false) => "findings-present",
        },
        blocking,
        findings,
        examined: BTreeMap::from([("paths", query.paths.len()), ("records", records)]),
        notices,
        verdict: JudgeVerdict {
            schema: 1,
            kind,
            bound: query
                .paths
                .iter()
                .map(|(path, bytes)| Bound {
                    path: path.clone(),
                    sha256: urzua_io::sha256_hex_of_bytes(bytes),
                })
                .collect(),
            base: query.base.clone(),
            person: query.person.clone(),
            whom,
            why,
            reasons,
        },
        harness_verdict: deciding,
    })
}

/// The editor hook's request for one path, as the adapter would build it.
fn request(query: &Query, abs: &Path, content: &str) -> Result<Request, Refusal> {
    let ask = match &query.ask {
        Some(a) => Some(
            serde_json::from_value(a.clone())
                .map_err(|e| usage(format!("'ask' is not {{available, why_not}}: {e}")))?,
        ),
        None => None,
    };
    Ok(Request {
        paths: vec![abs.to_string_lossy().to_string()],
        content: Some(content.to_string()),
        actor: query.actor.clone(),
        ask,
        ..Request::default()
    })
}

/// What `check --stdin-path` (with `--at <base>`) gives the proposed content:
/// the check the verdict was made from when it was asked the same, else a run
/// of its own. A commit base is never the same: the verdict is judged in a
/// checkout and names no commit in its findings.
fn proposed_check(
    config: Option<PathBuf>,
    query: &Query,
    repo_root: &Path,
    (rel, content): (&str, String),
    checks: &ProposalChecks,
) -> Result<Rc<CheckReport>, Failure> {
    let path = repo_root.join(rel);
    if query.base.is_none() {
        let asked = Proposal::at(repo_root, config.clone(), &path, &content);
        if let Some(outcome) = asked.and_then(|a| checks.of(&a)) {
            return outcome;
        }
    }
    let args = CheckArgs {
        stdin_path: Some(path),
        proposed: Some(content),
        at: query.base.clone(),
        ..CheckArgs::default()
    };
    execute(config, args).map(Rc::new)
}

/// The findings of the check of the proposed content, each needs-finding
/// carrying RFC-7's `needs`; `None` when no record type governs the path.
fn proposed_findings(
    checked: Result<Rc<CheckReport>, Failure>,
    rel: &str,
    notices: &mut Vec<Notice>,
) -> Option<Vec<Value>> {
    match checked {
        Ok(report) => Some(report.findings.iter().map(with_needs).collect()),
        Err(e) if e.message.starts_with("no record type governs ") => None,
        Err(e) => {
            notices.push(Notice {
                severity: NoticeSeverity::Warning,
                subject: "judge.check".to_string(),
                message: format!(
                    "{rel}: check --stdin-path could not run, so its findings are not listed: {}",
                    e.message
                ),
                detail: None,
            });
            None
        }
    }
}

/// A finding as `check` prints it; a needs-finding gains `needs: {group,
/// logins, resolved_at}`, or, with no full commit to name, is raised to
/// `error` without it (RFC-7 section 6).
fn with_needs(f: &Finding) -> Value {
    let mut v = serde_json::to_value(f).expect("a finding serializes");
    if f.rule != RULE_STATUS_DECIDER_GROUP_NEEDED {
        return v;
    }
    match needs_of(f) {
        Some(needs) => v["needs"] = json!(needs),
        None => v["severity"] = json!("error"),
    }
    v
}

fn needs_of(f: &Finding) -> Option<Needs> {
    let detail = f.detail.as_ref()?;
    match ["group", "logins", "authority_rev"].map(|key| detail.get(key)) {
        [Some(DetailValue::Text(group)), Some(DetailValue::List(logins)), Some(DetailValue::Text(rev))] => {
            Needs::resolved(group, logins, rev)
        }
        _ => None,
    }
}

enum Kind {
    Allow,
    Ask,
    Refuse,
}

/// One path's kind from the editor hook's verdict, with its causes and, for an
/// `ask`, the groups that must answer. An `ask` stands only for a person named
/// in the query who is in every group a needs-finding names (RFC-7 section 1).
fn kind_of(
    v: &Verdict,
    rel: &str,
    person: Option<&str>,
    findings: &[Value],
) -> (Kind, Vec<Cause>, Vec<String>, Value) {
    let shown = serde_json::to_value(v).expect("a verdict serializes");
    let cause = |rule: String, message: String| Cause {
        rule,
        path: Some(rel.to_string()),
        message,
    };
    match v.verdict {
        "allow" | "allow-with-warnings" | "not-governed" | "allow-unjudged" => {
            (Kind::Allow, Vec::new(), Vec::new(), shown)
        }
        "ask" => {
            let needs: Vec<&Value> = findings.iter().filter(|f| f["needs"].is_object()).collect();
            let groups: Vec<String> = needs
                .iter()
                .filter_map(|f| f["needs"]["group"].as_str().map(str::to_string))
                .collect();
            let member = |f: &&Value| {
                f["needs"]["logins"].as_array().is_some_and(|ls| {
                    ls.iter()
                        .filter_map(Value::as_str)
                        .any(|l| person.is_some_and(|p| l.eq_ignore_ascii_case(p)))
                })
            };
            let refused = |why: String| {
                (
                    Kind::Refuse,
                    vec![cause("harness.acceptance".to_string(), why)],
                    Vec::new(),
                    shown.clone(),
                )
            };
            if needs.is_empty() {
                return refused(format!("{rel}: the move needs a decider group that no committed authority table names, so no person can be asked"));
            }
            let Some(person) = person else {
                return refused(format!(
                    "{rel}: the move needs a person in {}, and the query names no person",
                    groups.join(", ")
                ));
            };
            if !needs.iter().all(member) {
                return refused(format!(
                    "{rel}: the move needs a person in {}, and '{person}' is not in every one",
                    groups.join(", ")
                ));
            }
            let why = needs
                .iter()
                .map(|f| {
                    cause(
                        RULE_STATUS_DECIDER_GROUP_NEEDED.to_string(),
                        f["message"].as_str().unwrap_or_default().to_string(),
                    )
                })
                .collect();
            (Kind::Ask, why, groups, shown)
        }
        _ => {
            let mut reasons: Vec<Cause> = v
                .findings
                .iter()
                .map(|f| {
                    cause(
                        f["rule"].as_str().unwrap_or_default().to_string(),
                        f["message"].as_str().unwrap_or_default().to_string(),
                    )
                })
                .collect();
            if reasons.is_empty() {
                reasons.push(cause(guardrail_rule(&v.message), v.message.clone()));
            }
            (Kind::Refuse, reasons, Vec::new(), shown)
        }
    }
}

/// `harness.<guardrail>` for a refusal that names its guardrail as
/// `urzua harness (<guardrail>)`, else the editor hook's.
fn guardrail_rule(message: &str) -> String {
    message
        .strip_prefix("urzua harness (")
        .and_then(|rest| rest.split_once(')'))
        .map_or("harness.editor-hook".to_string(), |(g, _)| {
            format!("harness.{g}")
        })
}

/// The query, held to RFC-7 section 3: strict in, so a key urzua does not
/// accept, a path given twice or a content that is not base64 is refused.
fn parse(input: &str) -> Result<Query, Refusal> {
    let value: Value = serde_json::from_str(input)
        .map_err(|e| usage(format!("the query is not one JSON document: {e}")))?;
    let Value::Object(map) = value else {
        return Err(usage("the query is not a JSON object"));
    };
    if map.contains_key("override") {
        return Err(usage("the query asks for an override; urzua judge is read-only and judges no override, which a person makes through `urzua harness run edit`"));
    }
    if let Some(key) = map.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(usage(format!(
            "the query carries '{key}', a key urzua judge does not accept"
        )));
    }
    if map.get("schema") != Some(&json!(1)) {
        return Err(usage("the query's schema is not 1"));
    }
    if map.get("query") != Some(&json!("judge")) {
        return Err(usage(
            "urzua judge answers only the judge query (`query: \"judge\"`)",
        ));
    }
    let base = nullable(&map, "base")?;
    if base.as_deref().is_some_and(|b| !is_full_commit(b)) {
        return Err(usage("base is a full commit id or null, never a ref name"));
    }
    let person = nullable(&map, "person")?;
    if person.as_deref() == Some("") {
        return Err(usage("person is a login or null, never empty"));
    }
    let actor = match map.get("actor") {
        None => None,
        Some(Value::String(a)) if a == "agent" => Some(a.clone()),
        Some(_) => return Err(usage("actor is 'agent' or absent: urzua judge judges an agent's proposed edit, and a person edits outside the harness")),
    };
    let ask = map.get("ask").cloned();
    if let Some(a) = &ask {
        if a.get("question") == Some(&json!(true)) {
            return Err(usage("ask.question asks for the question route, which stores a challenge; urzua judge is read-only"));
        }
    }
    Ok(Query {
        base,
        person,
        paths: paths(&map)?,
        actor,
        ask,
    })
}

fn nullable(map: &Map<String, Value>, key: &str) -> Result<Option<String>, Refusal> {
    match map.get(key) {
        None => Err(usage(format!(
            "the query has no '{key}' (null when there is none)"
        ))),
        Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(usage(format!("'{key}' is a string or null"))),
    }
}

fn paths(map: &Map<String, Value>) -> Result<Vec<(String, Vec<u8>)>, Refusal> {
    let Some(Value::Array(entries)) = map.get("paths") else {
        return Err(usage("the query has no 'paths' list"));
    };
    if entries.is_empty() {
        return Err(usage("the query names no path"));
    }
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for entry in entries {
        let Some(Value::String(path)) = entry.get("path") else {
            return Err(usage("each entry of 'paths' has a 'path' string"));
        };
        if let Some(key) = entry
            .as_object()
            .and_then(|o| o.keys().find(|k| *k != "path" && *k != "content"))
        {
            return Err(usage(format!(
                "an entry of 'paths' carries '{key}', a key urzua judge does not accept"
            )));
        }
        let relative = Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if path.is_empty() || !relative {
            return Err(usage(format!(
                "'{path}' is not a path relative to the repository's root"
            )));
        }
        if out.iter().any(|(p, _)| p == path) {
            return Err(usage(format!("'{path}' is named twice")));
        }
        let Some(Value::String(content)) = entry.get("content") else {
            return Err(usage(format!(
                "'{path}' has no 'content': a judge query carries the proposed bytes"
            )));
        };
        let bytes = base64(content)
            .ok_or_else(|| usage(format!("the content of '{path}' is not standard base64")))?;
        out.push((path.clone(), bytes));
    }
    Ok(out)
}

/// Standard base64 with padding (RFC 4648 section 4), strictly.
fn base64(text: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| -> Option<u32> {
        Some(u32::from(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        }))
    };
    let bytes = text.as_bytes();
    if bytes.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (i, quad) in bytes.chunks(4).enumerate() {
        let last = i + 1 == bytes.len() / 4;
        let pad = quad.iter().rev().take_while(|c| **c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &c in &quad[..4 - pad] {
            n = (n << 6) | digit(c)?;
        }
        n <<= 6 * pad as u32;
        // Non-canonical padding: bits the padding drops must be zero.
        if n & ((1u32 << (8 * pad as u32)) - 1) != 0 {
            return None;
        }
        let got = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&got[..3 - pad]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_is_decoded_strictly() {
        assert_eq!(base64("").unwrap(), b"");
        assert_eq!(base64("TQ==").unwrap(), b"M");
        assert_eq!(base64("TWE=").unwrap(), b"Ma");
        assert_eq!(base64("TWFu").unwrap(), b"Man");
        for bad in ["TQ", "T===", "TQ==TWFu", "@@@@", "TW Fu", "TR==", "TWF="] {
            assert!(base64(bad).is_none(), "{bad}");
        }
    }
}
