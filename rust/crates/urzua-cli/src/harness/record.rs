//! `urzua harness record`: the shared steps of the generated drafting and
//! lifecycle commands, in the binary so nothing executable is installed in the
//! repository.
//!
//! - `new <type> <title>`: scaffold through `urzua new`, snapshot the scaffold.
//! - `finish <record>`: refuse a change to anything the scaffold decided, stage,
//!   regenerate indexes, run `urzua check`.
//! - `amend-finish <record>`: an amendment only adds; stage, run `urzua check`.
//! - `repin <record> <reason>`, `reverify <record> <reason>`: only with a reason.
//! - `done <record>`: `urzua fix --apply`, the engine's computed value.
//!
//! It holds no schema knowledge: a record's shape comes from `urzua new` and the
//! configuration; the verdict comes from `urzua check`.
//!
//! Every step prints one JSON report on stdout and nothing on stderr (`MILE-366`,
//! `SPEC-2`): `status`, `schema_version`, the reports of the commands it ran in
//! `reports`, and urzua's own keys (`step`, `record`, `review`,
//! `pull_request_lines`, `message`, `problems`). A refusal is `not-run`,
//! exit 2.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde_json::{json, Map, Value};

const P: &str = "urzua harness record";

/// Why a step did not run: an `error_kinds` value of the contract and the error.
struct Refusal {
    kind: &'static str,
    error: String,
}

fn refuse(kind: &'static str, error: impl Into<String>) -> Refusal {
    Refusal {
        kind,
        error: error.into(),
    }
}

/// What a step gathered: the reports of the commands it ran and urzua's own keys.
#[derive(Default)]
struct Run {
    reports: Vec<Value>,
    record: Option<String>,
    review: Option<String>,
    pull_request_lines: Vec<String>,
    message: Option<String>,
    problems: Vec<String>,
}

impl Run {
    /// A run of urzua: (exit code, stdout), its report kept in `reports`.
    /// `URZUA_BIN` (or `URZUA`) names another build (a development build, a
    /// wrapper that pins `check`); otherwise this binary. What it writes on
    /// stderr is kept beside its report, never passed on.
    fn urzua(&mut self, args: &[&str]) -> Result<(i32, String), String> {
        let named = ["URZUA_BIN", "URZUA"]
            .iter()
            .find_map(|v| std::env::var_os(v).filter(|b| !b.is_empty()));
        let exe = match named {
            Some(b) => PathBuf::from(b),
            None => std::env::current_exe().map_err(|e| e.to_string())?,
        };
        let out = Command::new(exe)
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;
        let code = out.status.code().unwrap_or(1);
        let stdout = String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_string();
        let mut entry = Map::new();
        entry.insert("command".into(), json!(args));
        entry.insert("exit_code".into(), json!(code));
        entry.insert(
            "report".into(),
            serde_json::from_str(&stdout).unwrap_or_else(|_| Value::String(stdout.clone())),
        );
        if !out.stderr.is_empty() {
            entry.insert(
                "stderr".into(),
                Value::String(String::from_utf8_lossy(&out.stderr).into_owned()),
            );
        }
        self.reports.push(Value::Object(entry));
        Ok((code, stdout))
    }

    /// The status of the last command run, for a step that ends on its exit code.
    fn last_status(&self) -> Option<String> {
        self.reports.last()?["report"]["status"]
            .as_str()
            .map(str::to_string)
    }
}

/// How a step ended: its exit code, or why it did not run.
type Outcome = Result<u8, Refusal>;

fn exit_of(rc: i32) -> u8 {
    u8::try_from(rc).unwrap_or(1)
}

/// The one report a step prints.
fn report(step: &str, run: &Run, outcome: &Outcome) -> Value {
    let mut r = Map::new();
    let status = match outcome {
        Err(_) => "not-run".to_string(),
        Ok(0) => "ok".to_string(),
        Ok(_) => run.last_status().unwrap_or_else(|| "failed".to_string()),
    };
    r.insert("status".into(), json!(status));
    r.insert("step".into(), json!(step));
    if let Some(record) = &run.record {
        r.insert("record".into(), json!(record));
    }
    r.insert("reports".into(), Value::Array(run.reports.clone()));
    if let Some(review) = &run.review {
        r.insert("review".into(), json!(review));
    }
    if !run.pull_request_lines.is_empty() {
        r.insert("pull_request_lines".into(), json!(run.pull_request_lines));
    }
    if let Some(message) = &run.message {
        r.insert("message".into(), json!(message));
    }
    if !run.problems.is_empty() {
        r.insert("problems".into(), json!(run.problems));
    }
    if let Err(refusal) = outcome {
        r.insert("error".into(), json!(format!("{P}: {}", refusal.error)));
        r.insert("error_kinds".into(), json!([refusal.kind]));
    }
    r.insert("schema_version".into(), json!(crate::REPORT_SCHEMA_VERSION));
    r.insert("next_action".into(), Value::Null);
    r.insert("next_action_argv".into(), Value::Null);
    r.insert("next_action_reason".into(), Value::Null);
    r.insert("next_action_inputs".into(), json!([]));
    Value::Object(r)
}

fn git(args: &[&str]) -> Option<String> {
    let out = urzua_io::git::GitRun::new()
        .args(args)
        .discard_stderr()
        .output()
        .ok()?;
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_string()
    })
}

fn git_add(path: &str) -> Result<(), Refusal> {
    git(&["add", "--", path])
        .map(|_| ())
        .ok_or_else(|| refuse("environment", format!("git add {path} failed")))
}

/// Every value of `key` in a JSON document, depth first.
fn values_of(doc: &Value, key: &str, out: &mut Vec<Value>) {
    match doc {
        Value::Object(o) => {
            for (k, v) in o {
                if k == key {
                    out.push(v.clone());
                }
                values_of(v, key, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|v| values_of(v, key, out)),
        _ => {}
    }
}

fn first_of(text: &str, key: &str) -> Option<Value> {
    let doc: Value = serde_json::from_str(text).ok()?;
    let mut found = Vec::new();
    values_of(&doc, key, &mut found);
    found.into_iter().next()
}

/// The header lines of a record: between a first line `---` and the next `---`.
fn header(text: &str) -> Vec<&str> {
    let mut lines = text.lines();
    if lines.next() != Some("---") {
        return Vec::new();
    }
    lines.take_while(|l| *l != "---").collect()
}

fn snapshots(root: &Path) -> PathBuf {
    root.join(".urzua/cache/draft")
}

/// Keyed by the repository-relative path: folder records share one entry file name.
fn scaffold_of(root: &Path, path: &str) -> PathBuf {
    let given = Path::new(path);
    let absolute = match std::env::current_dir() {
        Ok(cwd) if given.is_relative() => cwd.join(given),
        _ => given.to_path_buf(),
    };
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let relative = absolute
        .strip_prefix(root)
        .or_else(|_| absolute.strip_prefix(&canonical_root))
        .unwrap_or(given);
    let mut key: PathBuf = relative
        .components()
        .filter(|c| matches!(c, std::path::Component::Normal(_)))
        .collect();
    let name = key.file_name().unwrap_or_default().to_string_lossy();
    let name = format!("{name}.scaffold");
    key.set_file_name(name);
    snapshots(root).join(key)
}

fn identity() -> Option<String> {
    std::env::var("URZUA_BY")
        .ok()
        .filter(|b| !b.is_empty())
        .or_else(|| git(&["config", "user.name"]).filter(|b| !b.is_empty()))
}

/// `urzua check <path>`; a refusal when it examined no record.
fn check_record(run: &mut Run, path: &str, done: &str) -> Outcome {
    let (rc, report) = run
        .urzua(&["check", path])
        .map_err(|e| refuse("environment", format!("could not run urzua check: {e}")))?;
    let examined = first_of(&report, "files_examined")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    if examined < 1 {
        return Err(refuse(
            "config",
            format!("urzua check examined no records; {path} is NOT verified"),
        ));
    }
    run.message = Some(format!("{done}; urzua check examined {examined} record(s)"));
    Ok(exit_of(rc))
}

fn new(run: &mut Run, root: &Path, ty: &str, title: &str) -> Outcome {
    let (rc, out) = run
        .urzua(&["new", ty, title])
        .map_err(|e| refuse("environment", format!("could not run urzua new: {e}")))?;
    if rc != 0 {
        return Ok(exit_of(rc));
    }
    let path = first_of(&out, "path")
        .and_then(|p| p.as_str().map(str::to_string))
        .filter(|p| Path::new(p).is_file())
        .ok_or_else(|| refuse("internal", "urzua new reported no record path"))?;
    run.record = Some(path.clone());
    let scaffold = scaffold_of(root, &path);
    let defaulted: Vec<String> = first_of(&out, "option_defaults")
        .and_then(|d| d.as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|d| d.get("field").and_then(|f| f.as_str()).map(str::to_string))
        .collect();
    std::fs::create_dir_all(scaffold.parent().unwrap_or(&snapshots(root)))
        .and_then(|()| std::fs::read_to_string(&path))
        .and_then(|text| std::fs::write(&scaffold, blank_fields(&text, &defaulted)))
        .map_err(|e| {
            refuse(
                "environment",
                format!("could not snapshot the scaffold of {path}: {e}"),
            )
        })?;
    Ok(0)
}

/// `text` with the header value of each field in `fields` emptied: a starting
/// value the author may change is, in the snapshot, a field left empty.
fn blank_fields(text: &str, fields: &[String]) -> String {
    let mut in_header = false;
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split_inclusive('\n').enumerate() {
        if line.trim_end() == "---" {
            in_header = i == 0;
        }
        let key = line.split(':').next().unwrap_or("");
        if in_header && i > 0 && line.contains(':') && fields.iter().any(|f| f == key) {
            out.push_str(key);
            out.push_str(":\n");
        } else {
            out.push_str(line);
        }
    }
    out
}

/// The header problems of `now` against the scaffold: a field renamed, added,
/// removed or moved, or a value the scaffold set changed. A field the scaffold
/// left empty (`Field:`, or `null` from an older urzua) may be filled.
fn header_problems(scaffold: &str, now: &str) -> Vec<String> {
    let (old, new) = (header(scaffold), header(now));
    let key = |l: &str| l.split(':').next().unwrap_or("").to_string();
    let value = |l: &str| match l.find(':') {
        Some(at) => l[at + 1..].trim_start_matches(' ').to_string(),
        None => l.to_string(),
    };
    let mut problems = Vec::new();
    for i in 0..old.len().max(new.len()) {
        let (o, n) = (
            old.get(i).copied().unwrap_or(""),
            new.get(i).copied().unwrap_or(""),
        );
        if key(o) != key(n) {
            problems.push(format!("header field {} became {}", key(o), key(n)));
        } else if value(n) != value(o) && value(o) != "null" && !value(o).is_empty() {
            problems.push(format!(
                "scaffolded value of {} was changed ({} -> {})",
                key(o),
                value(o),
                value(n)
            ));
        }
    }
    if problems.is_empty() && old.len() != new.len() {
        problems.push("the header's field count differs from the scaffold".to_string());
    }
    problems
}

fn finish(run: &mut Run, root: &Path, path: &str) -> Outcome {
    let scaffold = scaffold_of(root, path);
    let now = std::fs::read_to_string(path)
        .map_err(|_| refuse("usage", format!("{path} does not exist")))?;
    let before = std::fs::read_to_string(&scaffold)
        .map_err(|_| refuse("usage", format!("{path} was not scaffolded by '{P} new'")))?;
    // Never decide: only a field the scaffold left empty may change. A scaffolded
    // state, date or id is a decision or an identity, not content.
    run.problems = header_problems(&before, &now);
    if !run.problems.is_empty() {
        return Err(refuse(
            "usage",
            "refusing; a drafting command fills empty fields and the body only",
        ));
    }
    git_add(path)?;
    let (rc, idx) = run
        .urzua(&["index", "--apply"])
        .map_err(|e| refuse("environment", format!("could not run urzua index: {e}")))?;
    if rc != 0 {
        return Ok(exit_of(rc));
    }
    if let Ok(doc) = serde_json::from_str::<Value>(&idx) {
        let mut paths = Vec::new();
        values_of(&doc, "path", &mut paths);
        for p in paths.iter().filter_map(|p| p.as_str()) {
            if Path::new(p).is_file() {
                let _ = git_add(p);
            }
        }
    }
    check_record(run, path, &format!("wrote {path}"))
}

/// What an amendment is judged against, all read from the configuration:
/// the record type's revision log and the dated amendment form that
/// `section.amendment-dated` declares.
struct AmendmentForm {
    log_id: urzua_core::config::RevisionLogId,
    shape: urzua_core::config::RevisionLogShape,
    /// `appendable_sections`; empty when the rule declares none.
    dated: Vec<regex::Regex>,
}

impl AmendmentForm {
    fn of(config: &urzua_core::config::Config, path: &str) -> Self {
        let record_type = config
            .record_types
            .iter()
            .find(|(_, t)| t.governs_path(Path::new(path)))
            .map(|(name, _)| name.as_str())
            .unwrap_or_default();
        let opts: urzua_core::rules::AmendmentDatedOpts =
            config.rule_opts(urzua_core::rules::RULE_SECTION_AMENDMENT_DATED);
        AmendmentForm {
            log_id: config.revision_log_id(record_type),
            shape: config.revision_log_shape(record_type),
            dated: opts
                .appendable_sections
                .iter()
                .filter_map(|p| regex::Regex::new(p).ok())
                .collect(),
        }
    }
}

/// The problems of an amendment: every removed line is a change to existing
/// text, and it adds a dated amendment section and a revision-log row. The row
/// is counted by the reader `check` uses, before and after (`BUG-299`); the
/// section is an added `##` heading in the declared dated form, or any added
/// `##` heading where the configuration declares none.
fn amendment_problems(
    diff: &str,
    (before, after): (&str, &str),
    path: &str,
    form: &AmendmentForm,
) -> Vec<String> {
    let mut in_hunk = false;
    let mut removed = 0;
    for line in diff.lines() {
        if line.starts_with("@@") {
            in_hunk = true;
        } else if in_hunk && line.starts_with('-') {
            removed += 1;
        }
    }
    if removed != 0 {
        return vec![format!("refusing; an amendment only adds lines, and {removed} existing line(s) of {path} were changed or removed")];
    }
    let dated_heading = diff.lines().any(|l| {
        l.strip_prefix("+## ").is_some_and(|heading| {
            form.dated.is_empty() || form.dated.iter().any(|d| d.is_match(heading.trim()))
        })
    });
    if !dated_heading {
        return vec![format!(
            "refusing; no added dated amendment section in {path} (a `##` heading in the form section.amendment-dated declares)"
        )];
    }
    let rows =
        |text: &str| urzua_core::rules::revision_log_rows(text, &form.log_id, &form.shape).len();
    if rows(after) <= rows(before) {
        return vec![format!("refusing; no added revision-log row in {path}")];
    }
    Vec::new()
}

fn amend_finish(run: &mut Run, root: &Path, path: &str) -> Outcome {
    if !Path::new(path).is_file() {
        return Err(refuse("usage", format!("{path} does not exist")));
    }
    let diff = git(&["diff", "-U0", "HEAD", "--", path])
        .ok_or_else(|| refuse("environment", format!("git diff of {path} failed")))?;
    let config_path = crate::discovery::default_config_path(root);
    let config = crate::discovery::load_config(&config_path).map_err(|f| {
        refuse(
            "environment",
            format!("could not read the configuration: {}", f.message),
        )
    })?;
    let before = git(&["show", &format!("HEAD:{path}")]).unwrap_or_default();
    let after = std::fs::read_to_string(path)
        .map_err(|e| refuse("environment", format!("could not read {path}: {e}")))?;
    let form = AmendmentForm::of(&config, path);
    if let Some(problem) = amendment_problems(&diff, (&before, &after), path, &form)
        .into_iter()
        .next()
    {
        return Err(refuse("usage", problem));
    }
    git_add(path)?;
    check_record(run, path, &format!("amended {path}"))
}

fn needs_reason(reason: &str, what: &str) -> Result<(), Refusal> {
    if reason.trim().is_empty() || urzua_core::placeholders::is_printed(reason) {
        return Err(refuse("usage", format!("refusing; {what}")));
    }
    Ok(())
}

fn identity_or(what: &str) -> Result<String, Refusal> {
    identity().ok_or_else(|| {
        refuse(
            "environment",
            format!("no identity; set URZUA_BY to the person who authorised {what}"),
        )
    })
}

fn repin(run: &mut Run, path: &str, reason: &str) -> Outcome {
    needs_reason(reason, "a re-pin needs a non-empty reason that says what actually changed in the pinned code, not that the pin was stale")?;
    let by = identity_or("the re-pin")?;
    if run.urzua(&["fix", "--rebaseline", "--ids", path]).is_ok() {
        run.review = Some(format!(
            "the stale pins of {path} are in the first of reports: look at the diff of each pinned file before going on"
        ));
    }
    let (rc, out) = run
        .urzua(&[
            "fix",
            "--rebaseline",
            "--apply",
            "--ids",
            path,
            "--by",
            &by,
            "--actor",
            "agent",
            "--reason",
            reason,
        ])
        .map_err(|e| refuse("environment", format!("could not run urzua fix: {e}")))?;
    if !out.contains("\"status\": \"applied\"") {
        return Err(refuse("usage", format!("nothing was re-pinned for {path}")));
    }
    if rc != 0 {
        return Ok(exit_of(rc));
    }
    git_add(path)?;
    run.pull_request_lines
        .push(format!("Re-pin: {path} -- {reason}"));
    run.message = Some(
        "list every line of pull_request_lines in the pull request body for the reviewer"
            .to_string(),
    );
    Ok(0)
}

fn reverify(run: &mut Run, path: &str, reason: &str) -> Outcome {
    needs_reason(
        reason,
        "a renewal needs a non-empty reason that says what you checked, not that the claim was old",
    )?;
    let by = identity_or("the renewal")?;
    let review = run
        .urzua(&["reverify", "--ids", path])
        .map(|r| r.1)
        .unwrap_or_default();
    run.review = Some(format!(
        "the review of {path} is the first of reports: read every locator and span it lists before going on"
    ));
    let (rc, out) = run
        .urzua(&[
            "reverify", "--apply", "--ids", path, "--by", &by, "--actor", "agent", "--reason",
            reason,
        ])
        .map_err(|e| refuse("environment", format!("could not run urzua reverify: {e}")))?;
    if !out.contains("\"status\": \"applied\"") {
        return Err(refuse("usage", format!("nothing was renewed for {path}")));
    }
    if rc != 0 {
        return Ok(exit_of(rc));
    }
    git_add(path)?;
    if review.contains("\"check\": \"will-pin\"") {
        run.pull_request_lines
            .push(format!("Pinned: {path} -- {reason}"));
    }
    run.pull_request_lines
        .push(format!("Re-verified: {path} -- {reason}"));
    run.message = Some(
        "list every line of pull_request_lines in the pull request body for the reviewer"
            .to_string(),
    );
    Ok(0)
}

fn done(run: &mut Run, path: &str) -> Outcome {
    if !Path::new(path).exists() {
        return Err(refuse("usage", format!("{path} matched no record (an argument is a record's repo-relative path, not its id)")));
    }
    let by = identity_or("this")?;
    let (rc, out) = run
        .urzua(&[
            "fix", "--apply", "--ids", path, "--by", &by, "--actor", "agent",
        ])
        .map_err(|e| refuse("environment", format!("could not run urzua fix: {e}")))?;
    if !out.contains("\"computed_value\"") {
        return Err(refuse("usage", format!("the engine computed no value for {path} from its evidence, so nothing was set (add the evidence first, on each item of the record's completion criteria that the change delivered; the notices of the fix report in reports name any item still unresolved; this command never writes a value itself)")));
    }
    if rc != 0 {
        return Ok(exit_of(rc));
    }
    git_add(path)?;
    check_record(run, path, &format!("{path} updated by the engine"))
}

fn step_of(run: &mut Run, step: &str, args: &[String]) -> Outcome {
    let root = git(&["rev-parse", "--show-toplevel"])
        .map(PathBuf::from)
        .ok_or_else(|| refuse("environment", "not inside a git repository"))?;
    std::env::set_current_dir(&root)
        .map_err(|_| refuse("environment", format!("cannot enter {}", root.display())))?;
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match (step, a.as_slice()) {
        ("new", [ty, title]) => new(run, &root, ty, title),
        ("finish", [path]) => {
            run.record = Some((*path).to_string());
            finish(run, &root, path)
        }
        ("amend-finish", [path]) => {
            run.record = Some((*path).to_string());
            amend_finish(run, &root, path)
        }
        ("repin", [path, rest @ ..]) if rest.len() <= 1 => {
            run.record = Some((*path).to_string());
            repin(run, path, rest.first().unwrap_or(&""))
        }
        ("reverify", [path, rest @ ..]) if rest.len() <= 1 => {
            run.record = Some((*path).to_string());
            reverify(run, path, rest.first().unwrap_or(&""))
        }
        ("done", [path]) => {
            run.record = Some((*path).to_string());
            done(run, path)
        }
        _ => Err(refuse("usage", "usage: urzua harness record new <type> <title> | finish <record> | amend-finish <record> | repin <record> <reason> | reverify <record> <reason> | done <record>")),
    }
}

/// `step` and its arguments, run from the repository's top directory; prints
/// the step's one report.
pub fn run_record(step: &str, args: &[String]) -> ExitCode {
    let mut run = Run::default();
    let outcome = step_of(&mut run, step, args);
    use std::io::Write;
    let text = serde_json::to_string_pretty(&report(step, &run, &outcome)).unwrap_or_default();
    // writeln!, not println!: a closed stdout ends the run quietly (MILE-176).
    let _ = writeln!(std::io::stdout().lock(), "{text}");
    ExitCode::from(outcome.unwrap_or(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys this report adds to the contract's base report.
    const EXTENSION_KEYS: [&str; 7] = [
        "step",
        "record",
        "reports",
        "review",
        "pull_request_lines",
        "message",
        "problems",
    ];

    fn base_keys() -> Vec<String> {
        let schema = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/agent-cli-contract/schemas/report.schema.json");
        let schema: Value =
            serde_json::from_str(&std::fs::read_to_string(schema).unwrap()).unwrap();
        schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    }

    fn every_key_set() -> Run {
        Run {
            reports: vec![
                json!({"command": ["check"], "exit_code": 0, "report": {"status": "ok"}}),
            ],
            record: Some("docs/x.md".into()),
            review: Some("r".into()),
            pull_request_lines: vec!["Re-pin: docs/x.md -- y".into()],
            message: Some("m".into()),
            problems: vec!["p".into()],
        }
    }

    /// MILE-366: urzua's own keys never take the name of a base key of the
    /// contract's report, and every key of the report is one or the other.
    #[test]
    fn no_extension_key_of_the_record_report_is_a_base_key_of_the_contract() {
        let base = base_keys();
        assert!(base.iter().any(|k| k == "status"), "{base:?}");
        for key in EXTENSION_KEYS {
            assert!(!base.iter().any(|b| b == key), "{key} is a base key");
        }
        let run = every_key_set();
        for outcome in [Ok(0), Ok(1), Err(refuse("usage", "no"))] {
            let r = report("repin", &run, &outcome);
            for key in r.as_object().unwrap().keys() {
                assert!(
                    base.contains(key) || EXTENSION_KEYS.contains(&key.as_str()),
                    "{key} is neither a base key nor a declared extension key"
                );
            }
        }
        let all = report("repin", &run, &Ok(0));
        for key in EXTENSION_KEYS {
            assert!(all.get(key).is_some(), "{key} is never written: {all}");
        }
    }

    const SCAFFOLD: &str = "---\nStatus: Draft\nOwner: null\nDate: 2026-11-17\n---\n# x\n";

    #[test]
    fn only_a_null_field_may_be_filled() {
        assert!(
            header_problems(SCAFFOLD, &SCAFFOLD.replace("Owner: null", "Owner: ann")).is_empty()
        );
        let changed = header_problems(SCAFFOLD, &SCAFFOLD.replace("Draft", "Accepted"));
        assert_eq!(
            changed,
            ["scaffolded value of Status was changed (Draft -> Accepted)"]
        );
        let added = header_problems(SCAFFOLD, &SCAFFOLD.replace("Date:", "Extra: 1\nDate:"));
        assert!(
            added[0].starts_with("header field Date became Extra"),
            "{added:?}"
        );
        let removed = header_problems(SCAFFOLD, &SCAFFOLD.replace("Owner: null\n", ""));
        assert!(!removed.is_empty());
    }

    fn form(yaml_tail: &str) -> AmendmentForm {
        let config = urzua_core::config::parse(&format!(
            "schema_version: 2\nrecord_types:\n  note:\n    dir: docs/notes\n    required_fields: []\n    revision_log: {{heading: \"Revision log\"}}\n{yaml_tail}"
        ))
        .unwrap();
        AmendmentForm::of(&config, "docs/notes/NOTE-1-x.md")
    }

    #[test]
    fn an_amendment_only_adds() {
        let f = form("");
        let log = "## Revision log\n\n| Date | Change | Class |\n|---|---|---|\n";
        let before = format!("# x\n\n{log}| 2026-11-04 | Filed. | **substantive** |\n");
        let after = format!("{before}| 2026-11-17 | z | **substantive** |\n");
        let ok = "@@ -9,0 +10,3 @@\n+## Amendment (2026-11-17): y\n+| 2026-11-17 | z |\n";
        assert!(amendment_problems(ok, (&before, &after), "x", &f).is_empty());
        let removes = format!("{ok}@@ -3 +3 @@\n-old\n+new\n");
        assert!(
            amendment_problems(&removes, (&before, &after), "x", &f)[0].contains("1 existing line")
        );
        assert!(
            amendment_problems("@@ -1,0 +2 @@\n+| r |\n", (&before, &after), "x", &f)[0]
                .contains("no added dated amendment section")
        );
        assert!(amendment_problems(
            "@@ -1,0 +2 @@\n+## Amendment (d): t\n",
            (&before, &before),
            "x",
            &f
        )[0]
        .contains("revision-log row"));
        let dated = form("rules:\n  section.amendment-dated:\n    level: error\n    decision_types: {note: [Open]}\n    amendment_marker: ['^Amend']\n    appendable_sections: ['^Amended on']\n");
        assert!(
            amendment_problems(ok, (&before, &after), "x", &dated)[0].contains("dated amendment")
        );
    }

    #[test]
    fn a_field_left_empty_or_null_may_be_filled_and_a_scaffolded_value_may_not_change() {
        let scaffold = "---\nStatus: Proposed\nDeciders:\nTrack: null\n---\n";
        let filled = "---\nStatus: Proposed\nDeciders: a\nTrack: t\n---\n";
        assert!(header_problems(scaffold, filled).is_empty());
        let decided = "---\nStatus: Accepted\nDeciders: a\nTrack: t\n---\n";
        let p = header_problems(scaffold, decided);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("scaffolded value of Status"), "{p:?}");
    }
}
