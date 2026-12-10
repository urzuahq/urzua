//! `urzua doctor`'s `pr-author-evidence` check (`MILE-387`, `SPEC-15`): a
//! workflow step that opens pull requests as an App or as the workflow's own
//! token, while `authority.evidence` accepts only the author, opens pull
//! requests no decider's approval can clear. Reads files in the repository
//! only.

use std::collections::BTreeSet;
use std::path::Path;

use urzua_core::authority::EvidenceKind;
use urzua_core::config::Config;
use yaml_serde::Value;

use super::doctor::{DoctorCheck, DoctorStatus};

const CHECK: &str = "pr-author-evidence";

/// The commands and actions that open a pull request, as the words of a `run`
/// line or the prefix of a `uses`. `knope <workflow>` is resolved separately,
/// through the workflows in `knope.toml` that have a `CreatePullRequest` step.
const RUN_PHRASES: &[&[&str]] = &[&["gh", "pr", "create"]];
const USES_PREFIXES: &[&str] = &["peter-evans/create-pull-request"];
const KNOPE_PR_STEP: &str = "CreatePullRequest";
const APP_TOKEN_ACTION: &str = "actions/create-github-app-token";

#[derive(Debug, PartialEq, Eq)]
enum Identity {
    App,
    WorkflowToken,
}

impl Identity {
    fn describe(&self) -> &'static str {
        match self {
            Identity::App => "an App token",
            Identity::WorkflowToken => "the workflow's own token",
        }
    }
}

pub(super) fn pr_author_evidence_checks(
    config: &Config,
    repo_root: &Path,
    checks: &mut Vec<DoctorCheck>,
) {
    let Some(authority) = &config.authority else {
        return;
    };
    if authority.gates.is_empty() || authority.evidence.contains(&EvidenceKind::PrApprover) {
        return;
    }
    let knope = knope_pr_workflows(repo_root);
    let dir = repo_root.join(".github/workflows");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut files: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "yml" || e == "yaml"))
        .collect();
    files.sort();
    for path in files {
        let name = format!(
            ".github/workflows/{}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| yaml_serde::from_str::<Value>(&t).map_err(|e| e.to_string()));
        match parsed {
            Err(e) => checks.push(DoctorCheck::new(
                CHECK,
                DoctorStatus::Warn,
                format!("{name} could not be read as a workflow ({e}) -- cannot tell whether it opens pull requests as an App while `authority.evidence` accepts only `pr-author`"),
            )),
            Ok(doc) => {
                for (job, step, identity) in offending_steps(&doc, &knope) {
                    checks.push(DoctorCheck::new(
                        CHECK,
                        DoctorStatus::Warn,
                        format!(
                            "{name}: job `{job}`, step {step} opens pull requests with {}, while `authority.evidence` accepts only `pr-author`: such a pull request is authored by no decider, so a gated change in it can never be cleared by a decider's approval -- add `pr-approver` to `authority.evidence`, or open those pull requests under a person's identity",
                            identity.describe()
                        ),
                    ));
                }
            }
        }
    }
}

fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_mapping()?.get(key)
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// A job's steps that open pull requests under an App or workflow token:
/// `(job, step label, identity)`.
fn offending_steps(doc: &Value, knope: &BTreeSet<String>) -> Vec<(String, String, Identity)> {
    let mut out = Vec::new();
    let Some(jobs) = get(doc, "jobs").and_then(Value::as_mapping) else {
        return out;
    };
    for (job_key, job) in jobs {
        let job_name = text(job_key).unwrap_or_default();
        let steps = get(job, "steps").and_then(Value::as_sequence);
        let app_ids: BTreeSet<String> = steps
            .into_iter()
            .flatten()
            .filter(|s| uses_of(s).is_some_and(|u| u.starts_with(APP_TOKEN_ACTION)))
            .filter_map(|s| get(s, "id").and_then(text))
            .collect();
        for (i, step) in steps.into_iter().flatten().enumerate() {
            if !opens_pull_request(step, knope) {
                continue;
            }
            let Some(token) = step_token(step, job, doc) else {
                continue;
            };
            if let Some(identity) = classify(&token, &app_ids) {
                let label = get(step, "name")
                    .and_then(text)
                    .or_else(|| get(step, "id").and_then(text))
                    .map_or_else(|| format!("#{}", i + 1), |n| format!("`{n}`"));
                out.push((job_name.clone(), label, identity));
            }
        }
    }
    out
}

fn uses_of(step: &Value) -> Option<String> {
    get(step, "uses").and_then(text)
}

fn opens_pull_request(step: &Value, knope: &BTreeSet<String>) -> bool {
    if uses_of(step).is_some_and(|u| USES_PREFIXES.iter().any(|p| u.starts_with(p))) {
        return true;
    }
    let Some(run) = get(step, "run").and_then(text) else {
        return false;
    };
    run.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .any(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            RUN_PHRASES
                .iter()
                .any(|p| words.windows(p.len()).any(|w| w == *p))
                || knope_with_flags(&words, knope)
        })
}

fn knope_with_flags(words: &[&str], knope: &BTreeSet<String>) -> bool {
    words.iter().position(|w| *w == "knope").is_some_and(|i| {
        words[i + 1..]
            .iter()
            .find(|w| !w.starts_with('-'))
            .is_some_and(|w| knope.contains(*w))
    })
}

/// The token expression the step authenticates with: `with.token`, else
/// `GH_TOKEN` or `GITHUB_TOKEN` in `env` at step, job, then workflow level,
/// else the action's default.
fn step_token(step: &Value, job: &Value, doc: &Value) -> Option<String> {
    if let Some(t) = get(step, "with")
        .and_then(|w| get(w, "token"))
        .and_then(text)
    {
        return Some(t);
    }
    for scope in [step, job, doc] {
        if let Some(env) = get(scope, "env") {
            if let Some(t) = ["GH_TOKEN", "GITHUB_TOKEN"]
                .iter()
                .find_map(|k| get(env, k).and_then(text))
            {
                return Some(t);
            }
        }
    }
    uses_of(step)
        .filter(|u| u.starts_with("peter-evans/create-pull-request"))
        .map(|_| "${{ github.token }}".to_string())
}

fn classify(token: &str, app_ids: &BTreeSet<String>) -> Option<Identity> {
    let expr: String = token
        .trim()
        .strip_prefix("${{")?
        .strip_suffix("}}")?
        .split_whitespace()
        .collect();
    if expr == "github.token" || expr == "secrets.GITHUB_TOKEN" {
        return Some(Identity::WorkflowToken);
    }
    let id = expr
        .strip_prefix("steps.")?
        .strip_suffix(".outputs.token")?;
    app_ids.contains(id).then_some(Identity::App)
}

/// The names of the workflows in `knope.toml` that have a
/// `CreatePullRequest` step. Read as text: the file is only scanned for table
/// headers, `name` and `type` lines.
fn knope_pr_workflows(repo_root: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Ok(content) = std::fs::read_to_string(repo_root.join("knope.toml")) else {
        return out;
    };
    let mut current: Option<String> = None;
    let mut in_steps = false;
    for line in content.lines().map(str::trim) {
        if line.starts_with("[[workflows]]") {
            current = None;
            in_steps = false;
        } else if line.starts_with("[[workflows.steps]]") {
            in_steps = true;
        } else if line.starts_with('[') {
            in_steps = false;
        } else if let Some(v) = toml_string(line, "name").filter(|_| !in_steps) {
            current = Some(v);
        } else if toml_string(line, "type").is_some_and(|t| t == KNOPE_PR_STEP) {
            out.extend(current.clone());
        }
    }
    out
}

fn toml_string(line: &str, key: &str) -> Option<String> {
    let rest = line
        .strip_prefix(key)?
        .trim_start()
        .strip_prefix('=')?
        .trim();
    let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let inner = &rest[1..];
    Some(inner[..inner.find(quote)?].to_string())
}
