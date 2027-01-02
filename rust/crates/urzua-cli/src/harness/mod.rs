//! `urzua harness` (`ADR-89`, `MILE-198`): installs an agent harness bundle into a
//! repository and runs its cores.
//!
//! - `install`, `status`, `update`, `uninstall` and `adapters` manage the bundle
//!   embedded in this binary (`bundle`), keeping `.urzua/harness.lock` so drift is
//!   detectable (`lock`). The files a person also edits are shared, not owned: the
//!   agent's settings file is merged (`settings`) and the instructions file holds
//!   one marked block (`block`).
//! - `run edit` and `run session-start` are the guardrail cores (`run`). They speak
//!   a neutral request and verdict; an adapter's translator is the only thing that
//!   knows an agent.
//!
//! Nothing here names an agent: an adapter is a directory of the bundle, found by
//! its name.

mod block;
mod bundle;
pub(crate) mod gate;
mod hook;
pub(crate) use hook::pinned_git;
pub(crate) use hook::ADAPTER_ENV;
mod json;
mod limits;
mod lock;
mod parent_state;
mod post_command;
mod presence;
pub(crate) mod protected_judge;
pub(crate) mod receipt;
mod record;
mod run;
mod settings;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::config::Config;
use urzua_core::fix::ActorKind;
use urzua_core::harness::{HarnessDecl, GUARDRAILS};
use urzua_core::report::FailureKind;
use urzua_core::report::{CouldNotRun, Failure, Notice, NoticeSeverity, Report};

use crate::checked_write::{Entry, Runner, Target};
use crate::emit;
use crate::session::Workspace;
use json::J;
use lock::{BlockHash, EntryHash, Lock, LOCK_PATH};

pub use hook::run_hook;
pub use post_command::run_post_command;
pub use record::run_record;
pub use run::{run_answer, run_edit, run_judge, run_question, run_session_start};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One thing the bundle puts in the repository, and what became of it.
#[derive(serde::Serialize)]
struct Item {
    /// `file` (owned), `entry` (a hook entry merged into a shared settings file),
    /// `block` (the marked instructions block) or `lock`.
    kind: &'static str,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// install: `created`, `unchanged`, `merged`, `would-create`...; status: `ok`,
    /// `missing`, `modified`, `out-of-date`; update: `updated`, `kept-modified`...;
    /// all: `handed-over` for an edit entry that is agent-harness-kit's.
    state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl Item {
    fn settled(&self) -> bool {
        self.state == "ok" || self.state == settings::HANDED_OVER
    }
}

#[derive(serde::Serialize)]
struct HarnessReport {
    status: &'static str,
    action: &'static str,
    dry_run: bool,
    bundle_version: &'static str,
    adapters: Vec<String>,
    items: Vec<Item>,
    /// Guardrails the repository turned on that no chosen adapter can wire, and
    /// keys the build does not know: reported, never skipped.
    /// Set with `status` `not-run`: why the run refused (the published agent CLI contract).
    #[serde(
        rename = "error_kinds",
        skip_serializing_if = "Option::is_none",
        serialize_with = "urzua_core::report::optional_error_kinds"
    )]
    error_kind: Option<FailureKind>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    problems: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notices: Vec<Notice>,
    /// `status` only: which registration of the hooks is in effect, per adapter.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    registration: Vec<presence::Registration>,
    #[serde(skip)]
    exit: u8,
}

impl Report for HarnessReport {
    fn notices(&self) -> &[Notice] {
        &self.notices
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::from(self.exit)
    }
}

impl HarnessReport {
    fn new(action: &'static str, dry_run: bool, adapters: Vec<String>) -> Self {
        HarnessReport {
            status: "ok",
            action,
            dry_run,
            bundle_version: VERSION,
            adapters,
            items: Vec::new(),
            problems: Vec::new(),
            error_kind: None,
            notices: Vec::new(),
            registration: Vec::new(),
            exit: 0,
        }
    }

    fn item(&mut self, kind: &'static str, path: &str, key: Option<&str>, state: &str) {
        self.items.push(Item {
            kind,
            path: path.to_string(),
            key: key.map(str::to_string),
            state: state.to_string(),
            detail: None,
        });
    }

    /// Says more about the item added last.
    fn detail(&mut self, detail: Option<String>) {
        if let Some(item) = self.items.last_mut() {
            item.detail = detail;
        }
    }

    fn handed_over(&mut self, path: &str, key: &str) {
        self.item("entry", path, Some(key), settings::HANDED_OVER);
        self.detail(Some(settings::HANDED_OVER_DETAIL.to_string()));
    }

    fn notice(&mut self, severity: NoticeSeverity, message: String) {
        self.notices.push(Notice {
            severity,
            subject: "harness".to_string(),
            message,
            detail: None,
        });
    }

    /// The run changed nothing because it refused.
    fn refuse(mut self, why: String) -> Self {
        self.status = "not-run";
        self.error_kind = Some(FailureKind::Environment);
        self.exit = 2;
        self.problems.push(why);
        self
    }

    /// A refusal because the request itself was wrong.
    fn refuse_usage(self, why: String) -> Self {
        self.refuse(why).with_kind(FailureKind::Usage)
    }

    fn with_kind(mut self, kind: FailureKind) -> Self {
        self.error_kind = Some(kind);
        self
    }

    /// No item may say that it was written when the run refused: each says what
    /// the run would do once what refused it is cleared.
    fn nothing_was_done(&mut self) {
        for item in &mut self.items {
            item.state = match item.state.as_str() {
                "created" => "would-create",
                "merged" => "would-merge",
                "written" => "would-write",
                "updated" => "would-update",
                "forced" => "would-force",
                "removed" => "would-remove",
                other => other,
            }
            .to_string();
        }
    }

    /// Makes the changes in order, every one judged before the first is made. With
    /// `dry_run` they are only judged.
    fn make(&mut self, by: &Runner, changes: Vec<Change>) -> Result<(), String> {
        let judged = judged(by, changes).inspect_err(|_| self.nothing_was_done())?;
        if self.dry_run {
            return Ok(());
        }
        let all = judged.len();
        for (done, (path, text, ready)) in judged.into_iter().enumerate() {
            let changed = match ready {
                Ready::Write(target) => target.replace(text.as_deref().unwrap_or_default()),
                Ready::Remove(entry) => entry.remove(by.root, Path::new(&path)),
            };
            let verb = if text.is_some() { "write" } else { "remove" };
            changed.map_err(|e| {
                format!(
                    "could not {verb} {path}: {e}; {done} of {all} files were changed before it"
                )
            })?;
        }
        Ok(())
    }

    fn drift(mut self) -> Self {
        self.status = "drift";
        self.exit = 1;
        self
    }
}

/// Everything an action reads: the repository, its configuration and the
/// bundle files the chosen adapters install.
struct Env {
    root: PathBuf,
    harness: Option<HarnessDecl>,
    /// Each declared record type and its directory, which the generated
    /// drafting commands are made from.
    types: Vec<(String, String)>,
}

impl Env {
    fn limits(&self) -> urzua_core::harness::Limits {
        self.harness
            .as_ref()
            .map(|h| h.limits.clone())
            .unwrap_or_default()
    }
}

fn declared_types(config: &urzua_core::config::Config) -> Vec<(String, String)> {
    let mut types: Vec<(String, String)> = config
        .record_types
        .iter()
        .map(|(name, t)| (name.clone(), t.dir.clone()))
        .collect();
    types.sort();
    types
}

fn entry_hash(file: &str, entry: &settings::Entry, hash: String) -> EntryHash {
    EntryHash {
        file: file.to_string(),
        event: entry.event.clone(),
        matcher: entry.matcher.clone(),
        handler: entry.handler.clone(),
        hash,
    }
}

/// Whether a lock entry and a bundle entry are the same hook (event, matcher, handler).
fn same(e: &EntryHash, file: &str, w: &settings::Entry) -> bool {
    e.file == file && e.event == w.event && e.matcher == w.matcher && e.handler == w.handler
}

/// What the bundle wants in the repository for a set of adapters.
struct Desired {
    files: BTreeMap<String, String>,
    entries: Vec<(String, settings::Entry)>,
    /// (file, rendered block).
    block: Option<(String, String)>,
}

fn desired(env: &Env, adapters: &[String]) -> Result<Desired, String> {
    let mut want = Desired {
        files: BTreeMap::new(),
        entries: Vec::new(),
        block: None,
    };
    for name in adapters {
        let adapter = bundle::adapter(name).ok_or_else(|| unknown_adapter(name))?;
        for (path, content) in adapter.files {
            want.files.insert(path.to_string(), content.to_string());
        }
        if let Some(dir) = adapter.manifest().commands_dir {
            for (path, content) in commands(adapter, &dir, &env.types)? {
                want.files.insert(path, content);
            }
        }
        let fragment = json::parse(&render_fragment(adapter, &env.limits())?)
            .map_err(|e| format!("the {name} settings fragment is invalid: {e}"))?;
        for entry in settings::entries(&fragment)? {
            want.entries.push((adapter.manifest().settings_file, entry));
        }
    }
    if let Some(file) = env
        .harness
        .as_ref()
        .and_then(|h| h.instructions_file.clone())
    {
        want.block = Some((file, block::render(bundle::INSTRUCTIONS)));
    }
    Ok(want)
}

/// The adapter's settings fragment with every `"{{hook:EVENT}}"` replaced by
/// the hook command the adapter generates for that event (`hook::command`), and
/// every `{{limit:KEY}}` by the effective `harness.limits.KEY`, so an installed
/// value that differs from the configuration shows as out of date. No command
/// carries a file hash: nothing executable is installed.
fn render_fragment(
    adapter: &bundle::Adapter,
    limits: &urzua_core::harness::Limits,
) -> Result<String, String> {
    let mut text = adapter.settings_fragment.to_string();
    while let Some(at) = text.find("{{limit:") {
        let rest = &text[at + "{{limit:".len()..];
        let key = rest
            .find("}}")
            .map(|end| rest[..end].to_string())
            .filter(|k| urzua_core::harness::limits::limit_info(k).is_some())
            .ok_or_else(|| {
                format!(
                    "the {} settings fragment has a {{{{limit:}}}} that names no known limit",
                    adapter.name
                )
            })?;
        // Quoted in the fragment so it stays valid JSON; the value is a number.
        text = text
            .replace(
                &format!("\"{{{{limit:{key}}}}}\""),
                &limits.get(&key).to_string(),
            )
            .replace(
                &format!("{{{{limit:{key}}}}}"),
                &limits.get(&key).to_string(),
            );
    }
    while let Some(at) = text.find("\"{{hook:") {
        let rest = &text[at + "\"{{hook:".len()..];
        let event = rest.find("}}\"").map(|end| rest[..end].to_string());
        let command = event
            .as_deref()
            .and_then(|e| hook::command(adapter.name, e))
            .ok_or_else(|| {
                format!(
                    "the {} settings fragment has a {{{{hook:}}}} for an event its adapter has no hook command for",
                    adapter.name
                )
            })?;
        let marker = format!("\"{{{{hook:{}}}}}\"", event.unwrap_or_default());
        let quoted = serde_json::to_string(&command).expect("a string serializes");
        text = text.replace(&marker, &quoted);
    }
    Ok(text)
}

/// The slash commands an adapter installs (`ADR-89` section 1): the one generic
/// drafting template rendered for every declared record type, and the lifecycle
/// commands as they are. The type name and directory are the only things filled
/// in, both read from the configuration; the engine adds no schema knowledge.
fn commands(
    adapter: &bundle::Adapter,
    dir: &str,
    types: &[(String, String)],
) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let lifecycle: Vec<&str> = adapter
        .commands
        .iter()
        .map(|(n, _)| n.trim_end_matches(".md"))
        .filter(|n| *n != "draft")
        .collect();
    for (name, content) in adapter.commands {
        if *name == "draft.md" {
            for (ty, ty_dir) in types {
                if lifecycle.contains(&ty.as_str()) {
                    return Err(format!(
                        "the record type '{ty}' has the name of the lifecycle command /{ty}, so its drafting command would collide with it; rename the type"
                    ));
                }
                out.push((
                    format!("{dir}/{ty}.md"),
                    content.replace("{{type}}", ty).replace("{{dir}}", ty_dir),
                ));
            }
        } else {
            out.push((format!("{dir}/{name}"), content.to_string()));
        }
    }
    Ok(out)
}

fn unknown_adapter(name: &str) -> String {
    format!(
        "'{name}' is not an adapter this build embeds (it ships: {})",
        bundle::ADAPTERS
            .iter()
            .map(|a| a.name)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn read(root: &Path, rel: &str) -> Result<Option<String>, String> {
    match std::fs::read_to_string(root.join(rel)) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("could not read {rel}: {e}")),
    }
}

/// A file to write, or, without a text, to remove.
type Change = (String, Option<String>);

/// A [`Change`] that was judged and may be made.
enum Ready {
    Write(Target),
    Remove(Entry),
}

/// Each of the changes, or the refusal of the first that is refused. A file that
/// would keep its text is no change.
fn judged(
    by: &Runner,
    changes: Vec<Change>,
) -> Result<Vec<(String, Option<String>, Ready)>, String> {
    let mut wanted = Vec::new();
    for (path, text) in changes {
        if text.is_none() || read(by.root, &path)? != text {
            wanted.push((path, text));
        }
    }
    let ready = by.judge(|writer| {
        let one = |(path, text): &Change| match text {
            Some(text) => {
                let target = writer.check(Path::new(path))?;
                target.judge(text)?;
                Ok(Ready::Write(target))
            }
            None => writer.check_entry(Path::new(path)).map(Ready::Remove),
        };
        wanted.iter().map(one).collect::<Result<Vec<_>, _>>()
    })?;
    let both = wanted.into_iter().zip(ready);
    Ok(both.map(|((path, text), r)| (path, text, r)).collect())
}

/// A settings file as the merge sees it: its text and parse, or absent.
struct Settings {
    text: Option<String>,
    doc: J,
    /// The file was not in the canonical two-space form, so writing it back
    /// re-indents it.
    reformatted: bool,
}

fn load_settings(root: &Path, rel: &str) -> Result<Settings, String> {
    let text = read(root, rel)?;
    let doc = match &text {
        None => J::Obj(Vec::new()),
        Some(t) => json::parse(t).map_err(|e| {
            format!("{rel} is not valid JSON ({e}); the install will not guess, fix or move it")
        })?,
    };
    let reformatted = text
        .as_deref()
        .is_some_and(|t| t.trim_end_matches('\n') != doc.pretty());
    Ok(Settings {
        text,
        doc,
        reformatted,
    })
}

/// A settings file as it is written back.
fn settings_text(s: &Settings) -> String {
    let ends_with_newline = s.text.as_deref().is_none_or(|t| t.ends_with('\n'));
    let mut out = s.doc.pretty();
    if ends_with_newline {
        out.push('\n');
    }
    out
}

fn open(config: Option<PathBuf>) -> Result<(Env, Config), Failure> {
    let ws = Workspace::open(&[PathBuf::from(".")], config)?;
    if let Some(h) = &ws.config.harness {
        limits::activate(&h.limits);
    }
    let env = Env {
        root: ws.repo_root,
        types: declared_types(&ws.config),
        harness: ws.config.harness.clone(),
    };
    Ok((env, ws.config))
}

fn not_run(failure: Failure) -> ExitCode {
    emit(&CouldNotRun::from_failure(failure))
}

fn load_lock(env: &Env) -> Result<Option<Lock>, String> {
    read(&env.root, LOCK_PATH)?
        .map(|t| Lock::parse(&t))
        .transpose()
}

/// The adapters a run applies to: `--adapter`, else `harness.adapters`.
fn chosen_adapters(env: &Env, flag: Option<String>) -> Vec<String> {
    match flag {
        Some(name) => vec![name],
        None => env
            .harness
            .as_ref()
            .map(|h| h.adapters.clone())
            .unwrap_or_default(),
    }
}

/// Guardrails the repository turned on that none of `adapters` can wire, and
/// the keys this build does not know.
fn harness_problems(env: &Env, adapters: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut unknown, mut unprovided) = (Vec::new(), Vec::new());
    let Some(h) = &env.harness else {
        return (unknown, unprovided);
    };
    unknown.extend(h.problems.iter().cloned());
    for g in GUARDRAILS {
        if !h.enabled(g.name) {
            continue;
        }
        let provided = adapters.iter().any(|a| {
            bundle::adapter(a).is_some_and(|a| a.manifest().provides.iter().any(|p| p == g.name))
        });
        if !provided {
            unprovided.push(format!(
                "guardrail '{}' is enabled but no chosen adapter ({}) provides it in this bundle version",
                g.name,
                if adapters.is_empty() {
                    "none".to_string()
                } else {
                    adapters.join(", ")
                }
            ));
        }
    }
    (unknown, unprovided)
}

/// `past` is the tense of an item state: what happened, or what a dry run would do.
fn past(dry_run: bool, done: &'static str, would: &'static str) -> &'static str {
    if dry_run {
        would
    } else {
        done
    }
}

/// The settings file `file`, loaded once into `shared` and kept there while an
/// action merges, replaces or removes its entries.
fn shared_settings<'a>(
    root: &Path,
    shared: &'a mut BTreeMap<String, Settings>,
    file: &str,
) -> Result<&'a mut Settings, String> {
    match shared.entry(file.to_string()) {
        std::collections::btree_map::Entry::Occupied(o) => Ok(o.into_mut()),
        std::collections::btree_map::Entry::Vacant(v) => Ok(v.insert(load_settings(root, file)?)),
    }
}

/// Opens the repository and its lock. A repository whose harness is not
/// installed is a not-run; `hint` ends the message.
fn open_installed(config: Option<PathBuf>, hint: &str) -> Result<(Env, Config, Lock), ExitCode> {
    let (env, config) = open(config).map_err(not_run)?;
    match load_lock(&env) {
        Ok(Some(lock)) => Ok((env, config, lock)),
        Ok(None) => Err(not_run(Failure::environment(format!(
            "no {LOCK_PATH}: the harness is not installed{hint}"
        )))),
        Err(m) => Err(not_run(Failure::environment(m))),
    }
}

const INSTALL_HINT: &str = " (run `urzua harness install --adapter NAME`)";

// ---------------------------------------------------------------- install

pub fn run_install(
    config: Option<PathBuf>,
    adapter: Option<String>,
    dry_run: bool,
    actor: Option<ActorKind>,
) -> ExitCode {
    let (env, config) = match open(config) {
        Ok(opened) => opened,
        Err(m) => return not_run(m),
    };
    emit(&install(&env, &by(&env, &config, actor), adapter, dry_run))
}

fn by<'a>(env: &'a Env, config: &'a Config, actor: Option<ActorKind>) -> Runner<'a> {
    Runner {
        root: &env.root,
        config,
        actor,
    }
}

/// What an install has decided to write, collected before anything is written.
#[derive(Default)]
struct InstallPlan {
    conflicts: Vec<String>,
    file_writes: Vec<(String, String)>,
    shared: BTreeMap<String, Settings>,
    block_write: Option<(String, String)>,
}

fn install(env: &Env, by: &Runner, flag: Option<String>, dry_run: bool) -> HarnessReport {
    let adapters = chosen_adapters(env, flag);
    let mut report = HarnessReport::new("install", dry_run, adapters.clone());
    if adapters.is_empty() {
        report.notice(
            NoticeSeverity::Info,
            "no adapter is named (pass --adapter, or list adapters under `harness` in .urzua/config.yaml): nothing was installed and nothing is enabled".to_string(),
        );
        return report;
    }
    let (unknown, unprovided) = harness_problems(env, &adapters);
    if !unknown.is_empty() {
        return report.refuse_usage(unknown.join("; "));
    }
    let want = match desired(env, &adapters) {
        Ok(w) => w,
        Err(m) => return report.refuse(m),
    };
    let old_lock = load_lock(env).unwrap_or(None);
    let mut plan = InstallPlan::default();
    let planned = plan_install_files(
        env,
        &want,
        old_lock.as_ref(),
        dry_run,
        &mut report,
        &mut plan,
    )
    .and_then(|()| plan_install_entries(env, &want, dry_run, &mut report, &mut plan))
    .and_then(|()| plan_install_block(env, &want, dry_run, &mut report, &mut plan));
    if let Err(m) = planned {
        return report.refuse(m);
    }

    // A hand-copied first-generation editor hook wired beside the bundle's.
    for (file, s) in &plan.shared {
        let legacy = settings::legacy_commands(&s.doc);
        if !legacy.is_empty() {
            report.notice(
                NoticeSeverity::Warning,
                settings::legacy_warning(file, &legacy),
            );
        }
    }
    for message in presence::leftovers(&env.root, &adapters) {
        report.notice(NoticeSeverity::Warning, message);
    }
    if !plan.conflicts.is_empty() {
        report.nothing_was_done();
        return report.refuse(plan.conflicts.join("; "));
    }
    for (file, s) in &plan.shared {
        if s.reformatted {
            report.notice(
                NoticeSeverity::Warning,
                format!("{file} was not in the two-space JSON form, so it is re-indented when written; its keys and entries are unchanged"),
            );
        }
    }
    for p in &unprovided {
        report.notice(NoticeSeverity::Warning, p.clone());
    }
    report.problems.extend(unprovided);
    skipped_notice(env, &mut report);

    let new_lock = install_lock(&want, adapters);
    report.item(
        "lock",
        LOCK_PATH,
        None,
        past(dry_run, "written", "would-write"),
    );
    match report.make(by, install_changes(plan, &new_lock)) {
        Ok(()) => report,
        Err(m) => report.refuse(m),
    }
}

/// Names the guardrails the configuration leaves off and the key that turns
/// each on: an install skips nothing without saying so.
fn skipped_notice(env: &Env, report: &mut HarnessReport) {
    let off: Vec<&str> = GUARDRAILS
        .iter()
        .map(|g| g.name)
        .filter(|g| !env.harness.as_ref().is_some_and(|h| h.enabled(g)))
        .collect();
    if !off.is_empty() {
        report.notice(
            NoticeSeverity::Info,
            format!(
                "skipped by the configuration: the guardrail(s) {}; their hook entries are installed and say nothing while off. Each is enabled by harness.guardrails.<name>.enabled: true in .urzua/config.yaml",
                off.join(", ")
            ),
        );
    }
}

/// Whole files: create, or leave if identical. A different file is a person's
/// (or an older bundle's, which `update` replaces), never overwritten here.
fn plan_install_files(
    env: &Env,
    want: &Desired,
    old_lock: Option<&Lock>,
    dry_run: bool,
    report: &mut HarnessReport,
    plan: &mut InstallPlan,
) -> Result<(), String> {
    for (path, content) in &want.files {
        match read(&env.root, path)? {
            None => {
                report.item("file", path, None, past(dry_run, "created", "would-create"));
                plan.file_writes.push((path.clone(), content.clone()));
            }
            Some(existing) if lock::same_text(&existing, content) => {
                report.item("file", path, None, "unchanged");
            }
            Some(existing) => {
                let owned = old_lock
                    .and_then(|l| l.files.get(path))
                    .is_some_and(|h| lock::text_matches(h, &existing));
                report.item(
                    "file",
                    path,
                    None,
                    if owned { "out-of-date" } else { "modified" },
                );
                plan.conflicts.push(if owned {
                    format!("{path} is an older bundle file; run `urzua harness update`")
                } else {
                    format!("{path} exists and differs from the bundle; the install will not overwrite a file it does not own: move or delete it and install again")
                });
            }
        }
    }
    Ok(())
}

/// Hook entries merged into the shared settings file.
fn plan_install_entries(
    env: &Env,
    want: &Desired,
    dry_run: bool,
    report: &mut HarnessReport,
    plan: &mut InstallPlan,
) -> Result<(), String> {
    for (file, entry) in &want.entries {
        let s = shared_settings(&env.root, &mut plan.shared, file)?;
        let key = entry.key();
        let handover = settings::handover_in(&s.doc, entry);
        if handover == Some(Ok(())) {
            report.handed_over(file, &key);
            continue;
        }
        match settings::add(&mut s.doc, entry) {
            Err(m) => return Err(format!("{file}: {m}")),
            Ok(settings::Merged::Added) => report.item(
                "entry",
                file,
                Some(&key),
                past(dry_run, "merged", "would-merge"),
            ),
            Ok(settings::Merged::Unchanged) => report.item("entry", file, Some(&key), "unchanged"),
            Ok(settings::Merged::Edited) => {
                report.item("entry", file, Some(&key), "modified");
                plan.conflicts.push(match handover {
                    Some(Err(why)) => format!("{file}: {why}"),
                    _ => format!(
                        "{file} holds an entry for '{key}' that differs from the bundle's (a person edited it, or it is an older bundle's); the install will not guess"
                    ),
                });
            }
        }
    }
    Ok(())
}

/// The marked instructions block.
fn plan_install_block(
    env: &Env,
    want: &Desired,
    dry_run: bool,
    report: &mut HarnessReport,
    plan: &mut InstallPlan,
) -> Result<(), String> {
    match &want.block {
        None => {
            report.notice(
                NoticeSeverity::Info,
                "skipped: the agent-instructions block, because harness.instructions_file is not set (set it to the file the agent reads, such as AGENTS.md); the engine assumes no file name".to_string(),
            );
        }
        Some((file, rendered)) => {
            let text = read(&env.root, file)?.unwrap_or_default();
            match block::apply(&text, rendered) {
                Err(m) => return Err(format!("{file}: {m}")),
                Ok(new) if new == text => report.item("block", file, None, "unchanged"),
                Ok(new) => {
                    report.item("block", file, None, past(dry_run, "written", "would-write"));
                    plan.block_write = Some((file.clone(), new));
                }
            }
        }
    }
    Ok(())
}

fn install_lock(want: &Desired, adapters: Vec<String>) -> Lock {
    let mut new_lock = Lock::new(adapters);
    new_lock.adapters.sort();
    for (path, content) in &want.files {
        new_lock
            .files
            .insert(path.clone(), lock::text_hash(content));
    }
    for (file, entry) in &want.entries {
        new_lock.entries.push(entry_hash(file, entry, entry.hash()));
    }
    if let Some((file, rendered)) = &want.block {
        new_lock.blocks.push(BlockHash {
            file: file.clone(),
            hash: lock::text_hash(rendered),
        });
    }
    new_lock
}

fn install_changes(plan: InstallPlan, new_lock: &Lock) -> Vec<Change> {
    let shared = plan
        .shared
        .iter()
        .map(|(f, s)| (f.clone(), settings_text(s)));
    let lock = (LOCK_PATH.to_string(), new_lock.to_text());
    plan.file_writes
        .iter()
        .cloned()
        .chain(shared)
        .chain(plan.block_write.clone())
        .chain([lock])
        .map(|(path, text)| (path, Some(text)))
        .collect()
}

// ----------------------------------------------------------------- status

pub fn run_status(config: Option<PathBuf>) -> ExitCode {
    let (env, _, lock) = match open_installed(config, INSTALL_HINT) {
        Ok(opened) => opened,
        Err(code) => return code,
    };
    emit(&status(&env, &lock))
}

/// A status report and whether any item in it has drifted.
struct StatusRun {
    report: HarnessReport,
    drift: bool,
}

impl StatusRun {
    fn mark(&mut self, kind: &'static str, path: &str, key: Option<&str>, state: &str) {
        self.report.item(kind, path, key, state);
        self.drift |= self.report.items.last().is_some_and(|i| !i.settled());
    }
}

fn status(env: &Env, lock: &Lock) -> HarnessReport {
    let mut run = StatusRun {
        report: HarnessReport::new("status", false, lock.adapters.clone()),
        drift: false,
    };
    let want = match desired(env, &lock.adapters) {
        Ok(w) => w,
        Err(m) => return run.report.refuse(m),
    };
    status_bundle_version(lock, env.harness.as_ref(), &mut run);
    let checked = status_files(env, lock, &want, &mut run)
        .and_then(|()| status_entries(env, lock, &want, &mut run))
        .and_then(|()| status_blocks(env, lock, &want, &mut run));
    if let Err(m) = checked {
        return run.report.refuse(m);
    }
    let StatusRun { mut report, drift } = run;
    for message in crate::commands::doctor::git_hook_problems(&env.root) {
        report.notice(NoticeSeverity::Warning, format!("git hook: {message}"));
    }
    report.notice(
        NoticeSeverity::Info,
        "a local settings file next to the project settings file (settings.local.json) and the user-level settings are neither read nor written: a hook entry wired only there is not seen".to_string(),
    );
    let (unknown, unprovided) = harness_problems(env, &lock.adapters);
    report.problems.extend(unknown);
    report.problems.extend(unprovided);
    // A setting that switches every hook off shows in no hook entry.
    report
        .problems
        .extend(run::kill_switch_messages(&env.root, lock));
    report
        .problems
        .extend(presence::leftovers(&env.root, &lock.adapters));
    report.registration = lock
        .adapters
        .iter()
        .filter_map(|a| presence::registration(&env.root, a))
        .collect();
    if drift || !report.problems.is_empty() {
        report = report.drift();
    }
    report
}

/// Whether version `a` is older than `b`, comparing their dotted numbers as
/// numbers (`0.10.0` is newer than `0.9.0`; as text it is older). A part that
/// is not a number counts by its leading digits; versions equal in every number
/// compare as text, so a pre-release suffix still orders.
pub(super) fn version_is_older(a: &str, b: &str) -> bool {
    let numbers = |v: &str| -> Vec<u64> {
        v.split('.')
            .map(|part| {
                part.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    };
    match numbers(a).cmp(&numbers(b)) {
        std::cmp::Ordering::Equal => a < b,
        order => order.is_lt(),
    }
}

/// What an agent is told to do about a binary older than the bundle.
pub(super) fn update_phrase(harness: Option<&HarnessDecl>) -> String {
    harness.and_then(|h| h.update_command.as_ref()).map_or_else(
        || "update urzua".to_string(),
        |c| format!("update urzua: run `{c}`"),
    )
}

fn status_bundle_version(lock: &Lock, harness: Option<&HarnessDecl>, run: &mut StatusRun) {
    if lock.bundle_version == VERSION {
        return;
    }
    let older = version_is_older(&lock.bundle_version, VERSION);
    run.report.notice(
        NoticeSeverity::Warning,
        if older {
            format!("the installed bundle is {} and this binary is {VERSION}: run `urzua harness update`", lock.bundle_version)
        } else {
            format!("the installed bundle is {} and this binary is only {VERSION}: {}", lock.bundle_version, update_phrase(harness))
        },
    );
    run.mark("lock", LOCK_PATH, None, "out-of-date");
}

fn status_files(env: &Env, lock: &Lock, want: &Desired, run: &mut StatusRun) -> Result<(), String> {
    for (path, locked) in &lock.files {
        let state = match read(&env.root, path)? {
            None => "missing",
            Some(t) if !lock::text_matches(locked, &t) => "modified",
            Some(_) => match want.files.get(path) {
                Some(bundle) if !lock::text_matches(locked, bundle) => "out-of-date",
                _ => "ok",
            },
        };
        run.mark("file", path, None, state);
    }
    // A file the bundle now wants that the lock does not know yet (a command for
    // a record type added since the install) is missing until `update` writes it.
    // One that exists is a person's file under the bundle's name (`update` kept
    // it): it is not missing, and it is not the install's until `update --force`.
    for (path, bundle) in want
        .files
        .iter()
        .filter(|(p, _)| !lock.files.contains_key(*p))
    {
        let state = match read(&env.root, path)? {
            None => "missing",
            Some(t) if lock::same_text(&t, bundle) => "out-of-date",
            Some(_) => "modified",
        };
        run.mark("file", path, None, state);
    }
    Ok(())
}

fn status_entries(
    env: &Env,
    lock: &Lock,
    want: &Desired,
    run: &mut StatusRun,
) -> Result<(), String> {
    let mut cache: BTreeMap<String, Option<J>> = BTreeMap::new();
    for e in &lock.entries {
        if !cache.contains_key(&e.file) {
            let s = load_settings(&env.root, &e.file)?;
            cache.insert(e.file.clone(), s.text.map(|_| s.doc));
        }
        let doc = cache[&e.file].as_ref();
        let ours = want.entries.iter().find(|(f, w)| same(e, f, w));
        let stale = ours.is_some_and(|(_, w)| w.hash() != e.hash);
        let handover = doc
            .zip(ours)
            .and_then(|(doc, (_, w))| settings::handover_in(doc, w));
        let state = match doc.and_then(|doc| settings::find(doc, &e.event, &e.matcher, &e.handler))
        {
            None => "missing",
            Some(_) if handover == Some(Ok(())) && !stale => {
                run.report.handed_over(&e.file, &e.key());
                continue;
            }
            Some(h) if handover != Some(Ok(())) && lock::hash(&h.compact()) != e.hash => "modified",
            Some(_) if stale => "out-of-date",
            Some(_) => "ok",
        };
        run.mark("entry", &e.file, Some(&e.key()), state);
        run.report.detail(handover.and_then(Result::err));
    }
    Ok(())
}

fn status_blocks(
    env: &Env,
    lock: &Lock,
    want: &Desired,
    run: &mut StatusRun,
) -> Result<(), String> {
    for b in &lock.blocks {
        let state = match read(&env.root, &b.file)? {
            None => "missing",
            Some(t) => match block::extract(&t) {
                Err(_) | Ok(None) => "missing",
                Ok(Some(found)) if !lock::text_matches(&b.hash, found) => "modified",
                Ok(Some(_)) => match &want.block {
                    Some((_, rendered)) if !lock::text_matches(&b.hash, rendered) => "out-of-date",
                    _ => "ok",
                },
            },
        };
        run.mark("block", &b.file, None, state);
    }
    Ok(())
}

// ----------------------------------------------------------------- update

pub fn run_update(
    config: Option<PathBuf>,
    force: bool,
    dry_run: bool,
    actor: Option<ActorKind>,
) -> ExitCode {
    let (env, config, lock) = match open_installed(config, INSTALL_HINT) {
        Ok(opened) => opened,
        Err(code) => return code,
    };
    emit(&update(
        &env,
        &by(&env, &config, actor),
        &lock,
        force,
        dry_run,
    ))
}

/// An update in progress: the report, the lock it is building, and the writes
/// it has decided on.
struct UpdateRun<'a> {
    env: &'a Env,
    old: &'a Lock,
    want: Desired,
    force: bool,
    dry_run: bool,
    report: HarnessReport,
    lock: Lock,
    /// A file a person changed was left as it is.
    kept: bool,
    file_writes: Vec<(String, String)>,
    deletes: Vec<String>,
    shared: BTreeMap<String, Settings>,
    block_writes: Vec<(String, String)>,
}

fn update(env: &Env, by: &Runner, old: &Lock, force: bool, dry_run: bool) -> HarnessReport {
    let mut run = match plan_update(env, old, force, dry_run) {
        Ok(run) => run,
        Err(report) => return *report,
    };
    run.report.item(
        "lock",
        LOCK_PATH,
        None,
        past(dry_run, "written", "would-write"),
    );
    let (unknown, unprovided) = harness_problems(env, &old.adapters);
    for p in unknown.iter().chain(&unprovided) {
        run.report.notice(NoticeSeverity::Warning, p.clone());
    }
    run.report.problems.extend(unknown);
    run.report.problems.extend(unprovided);
    let changes = run.changes();
    let mut report = run.report;
    if let Err(m) = report.make(by, changes) {
        return report.refuse(m);
    }
    if run.kept {
        report.notice(
            NoticeSeverity::Warning,
            "a file a person changed was left as it is (pass --force to overwrite it)".to_string(),
        );
        report = report.drift();
    }
    report
}

/// What `urzua harness update` at this build would do to `rel` in the tree at
/// `root`, the state before the change, the bundle rendered as
/// `update --dry-run` renders it: whether it would change `before` (the
/// file's text before the change), and the text it would leave there (`None`
/// for a removal or where it does not write `rel`). Nothing is written.
/// `(false, None)` where no harness is installed or the update would refuse.
pub(super) fn update_writes(
    root: &Path,
    config: &urzua_core::config::Config,
    rel: &str,
    before: Option<&str>,
) -> (bool, Option<String>) {
    let env = Env {
        root: root.to_path_buf(),
        harness: config.harness.clone(),
        types: declared_types(config),
    };
    let Ok(Some(old)) = load_lock(&env) else {
        return (false, None);
    };
    let Ok(run) = plan_update(&env, &old, false, true) else {
        return (false, None);
    };
    match run.planned(rel) {
        Some(Some(text)) => (before != Some(text.as_str()), Some(text)),
        Some(None) => (before.is_some(), None),
        None => (false, None),
    }
}

/// The writes an update would make, or the refusal.
fn plan_update<'a>(
    env: &'a Env,
    old: &'a Lock,
    force: bool,
    dry_run: bool,
) -> Result<UpdateRun<'a>, Box<HarnessReport>> {
    let report = HarnessReport::new("update", dry_run, old.adapters.clone());
    let want = match desired(env, &old.adapters) {
        Ok(w) => w,
        Err(m) => return Err(Box::new(report.refuse(m))),
    };
    let mut run = UpdateRun {
        env,
        old,
        want,
        force,
        dry_run,
        report,
        lock: Lock::new(old.adapters.clone()),
        kept: false,
        file_writes: Vec::new(),
        deletes: Vec::new(),
        shared: BTreeMap::new(),
        block_writes: Vec::new(),
    };
    let planned = run
        .wanted_files()
        .and_then(|()| run.retired_files())
        .and_then(|()| run.wanted_entries())
        .and_then(|()| run.retired_entries())
        .and_then(|()| run.block());
    if let Err(m) = planned {
        return Err(Box::new(run.report.refuse(m)));
    }
    Ok(run)
}

impl UpdateRun<'_> {
    /// Files the bundle wants: create, update what the lock owns, keep what a
    /// person changed.
    fn wanted_files(&mut self) -> Result<(), String> {
        for (path, content) in &self.want.files {
            let locked = self.old.files.get(path);
            let want_hash = lock::text_hash(content);
            let state = match read(&self.env.root, path)? {
                None => {
                    self.file_writes.push((path.clone(), content.clone()));
                    self.lock.files.insert(path.clone(), want_hash);
                    past(self.dry_run, "created", "would-create")
                }
                Some(t) if lock::same_text(&t, content) => {
                    self.lock.files.insert(path.clone(), want_hash);
                    "unchanged"
                }
                Some(t) if locked.is_some_and(|h| lock::text_matches(h, &t)) || self.force => {
                    self.file_writes.push((path.clone(), content.clone()));
                    self.lock.files.insert(path.clone(), want_hash);
                    if locked.is_some_and(|h| lock::text_matches(h, &t)) {
                        past(self.dry_run, "updated", "would-update")
                    } else {
                        past(self.dry_run, "forced", "would-force")
                    }
                }
                Some(_) => {
                    self.kept = true;
                    // The old hash stays, so `status` keeps reporting the change.
                    if let Some(h) = locked {
                        self.lock.files.insert(path.clone(), h.clone());
                    }
                    "kept-modified"
                }
            };
            self.report.item("file", path, None, state);
        }
        Ok(())
    }

    /// Files the old lock owns that the bundle no longer wants.
    fn retired_files(&mut self) -> Result<(), String> {
        for (path, locked) in &self.old.files {
            if self.want.files.contains_key(path) {
                continue;
            }
            match read(&self.env.root, path)? {
                None => self.report.item("file", path, None, "gone"),
                Some(t) if lock::text_matches(locked, &t) || self.force => {
                    self.deletes.push(path.clone());
                    self.report.item(
                        "file",
                        path,
                        None,
                        past(self.dry_run, "removed", "would-remove"),
                    );
                }
                Some(_) => {
                    self.kept = true;
                    self.lock.files.insert(path.clone(), locked.clone());
                    self.report.item("file", path, None, "kept-modified");
                }
            }
        }
        Ok(())
    }

    /// Hook entries the bundle wants in the shared settings files.
    fn wanted_entries(&mut self) -> Result<(), String> {
        for (file, entry) in &self.want.entries {
            let s = shared_settings(&self.env.root, &mut self.shared, file)?;
            let key = entry.key();
            let locked = self.old.entries.iter().find(|e| same(e, file, entry));
            let handover = settings::handover_in(&s.doc, entry);
            if handover == Some(Ok(())) {
                self.report.handed_over(file, &key);
                self.lock
                    .entries
                    .push(entry_hash(file, entry, entry.hash()));
                continue;
            }
            let found =
                settings::find(&s.doc, &entry.event, &entry.matcher, &entry.handler).cloned();
            let state = match found {
                None => {
                    let _ = settings::add(&mut s.doc, entry);
                    past(self.dry_run, "merged", "would-merge")
                }
                Some(h) if h == entry.hook => "unchanged",
                Some(h)
                    if locked.is_some_and(|l| l.hash == lock::hash(&h.compact())) || self.force =>
                {
                    if let Err(m) = settings::replace(&mut s.doc, entry) {
                        return Err(format!("{file}: {m}"));
                    }
                    past(self.dry_run, "updated", "would-update")
                }
                Some(_) => {
                    self.kept = true;
                    "kept-modified"
                }
            };
            self.report.item("entry", file, Some(&key), state);
            let hash = if state == "kept-modified" {
                self.report.detail(handover.and_then(Result::err));
                locked
                    .map(|l| l.hash.clone())
                    .unwrap_or_else(|| entry.hash())
            } else {
                entry.hash()
            };
            self.lock.entries.push(entry_hash(file, entry, hash));
        }
        Ok(())
    }

    /// Entries the old lock owns that the bundle no longer wants.
    fn retired_entries(&mut self) -> Result<(), String> {
        for e in &self.old.entries {
            if self.want.entries.iter().any(|(f, w)| same(e, f, w)) {
                continue;
            }
            let Some(s) = self.shared.get_mut(&e.file) else {
                continue;
            };
            let key = e.key();
            match settings::find(&s.doc, &e.event, &e.matcher, &e.handler) {
                None => self.report.item("entry", &e.file, Some(&key), "gone"),
                Some(h) if lock::hash(&h.compact()) == e.hash || self.force => {
                    settings::remove(&mut s.doc, &e.event, &e.matcher, &e.handler);
                    self.report.item(
                        "entry",
                        &e.file,
                        Some(&key),
                        past(self.dry_run, "removed", "would-remove"),
                    );
                }
                Some(_) => {
                    self.kept = true;
                    self.lock.entries.push(e.clone());
                    self.report
                        .item("entry", &e.file, Some(&key), "kept-modified");
                }
            }
        }
        Ok(())
    }

    /// The marked instructions block.
    fn block(&mut self) -> Result<(), String> {
        let Some((file, rendered)) = &self.want.block else {
            return Ok(());
        };
        let text = read(&self.env.root, file)?.unwrap_or_default();
        let locked = self.old.blocks.iter().find(|b| b.file == *file);
        let current = match block::extract(&text) {
            Ok(c) => c.map(str::to_string),
            Err(m) => return Err(format!("{file}: {m}")),
        };
        let state = match &current {
            Some(c) if c == rendered => "unchanged",
            Some(c) if locked.is_some_and(|l| lock::text_matches(&l.hash, c)) || self.force => {
                past(self.dry_run, "updated", "would-update")
            }
            Some(_) => "kept-modified",
            None => past(self.dry_run, "written", "would-write"),
        };
        if state == "kept-modified" {
            self.kept = true;
            if let Some(l) = locked {
                self.lock.blocks.push(l.clone());
            }
        } else {
            self.lock.blocks.push(BlockHash {
                file: file.clone(),
                hash: lock::text_hash(rendered),
            });
            if state != "unchanged" {
                match block::apply(&text, rendered) {
                    Ok(new) => self.block_writes.push((file.clone(), new)),
                    Err(m) => return Err(format!("{file}: {m}")),
                }
            }
        }
        self.report.item("block", file, None, state);
        Ok(())
    }

    /// The text the update would leave at `rel`: `Some(None)` for a removal,
    /// `None` where it does not write `rel`. The last write it makes wins.
    fn planned(&self, rel: &str) -> Option<Option<String>> {
        let mut changes = self.changes();
        changes
            .iter()
            .rposition(|(path, _)| path == rel)
            .map(|at| changes.swap_remove(at).1)
    }

    fn changes(&self) -> Vec<Change> {
        let text = |(path, text): &(String, String)| (path.clone(), Some(text.clone()));
        let shared = self.shared.iter();
        self.file_writes
            .iter()
            .map(text)
            .chain(self.deletes.iter().map(|path| (path.clone(), None)))
            .chain(shared.map(|(file, s)| (file.clone(), Some(settings_text(s)))))
            .chain(self.block_writes.iter().map(text))
            .chain([(LOCK_PATH.to_string(), Some(self.lock.to_text()))])
            .collect()
    }
}

// -------------------------------------------------------------- uninstall

pub fn run_uninstall(config: Option<PathBuf>, dry_run: bool, actor: Option<ActorKind>) -> ExitCode {
    let (env, config, lock) = match open_installed(config, ", nothing to remove") {
        Ok(opened) => opened,
        Err(code) => return code,
    };
    emit(&uninstall(&env, &by(&env, &config, actor), &lock, dry_run))
}

/// An uninstall in progress: the report and the removals it has decided on.
struct UninstallRun<'a> {
    env: &'a Env,
    lock: &'a Lock,
    dry_run: bool,
    report: HarnessReport,
    /// A file or entry a person changed was left in place.
    kept: bool,
    deletes: Vec<String>,
    shared: BTreeMap<String, Settings>,
    block_writes: Vec<(String, String)>,
}

fn uninstall(env: &Env, by: &Runner, lock: &Lock, dry_run: bool) -> HarnessReport {
    let mut run = UninstallRun {
        env,
        lock,
        dry_run,
        report: HarnessReport::new("uninstall", dry_run, lock.adapters.clone()),
        kept: false,
        deletes: Vec::new(),
        shared: BTreeMap::new(),
        block_writes: Vec::new(),
    };
    let planned = run
        .files()
        .and_then(|()| run.entries())
        .and_then(|()| run.blocks());
    if let Err(m) = planned {
        return run.report.refuse(m);
    }
    run.report.item(
        "lock",
        LOCK_PATH,
        None,
        past(dry_run, "removed", "would-remove"),
    );

    let changes = run.changes();
    let mut report = run.report;
    if let Err(m) = report.make(by, changes) {
        return report.refuse(m);
    }
    if run.kept {
        report.notice(
            NoticeSeverity::Warning,
            "a file or entry a person changed was left in place; remove it by hand".to_string(),
        );
        report = report.drift();
    }
    report
}

impl UninstallRun<'_> {
    fn files(&mut self) -> Result<(), String> {
        for (path, locked) in &self.lock.files {
            let state = match read(&self.env.root, path)? {
                None => "missing",
                Some(t) if lock::text_matches(locked, &t) => {
                    self.deletes.push(path.clone());
                    past(self.dry_run, "removed", "would-remove")
                }
                Some(_) => {
                    self.kept = true;
                    "kept-modified"
                }
            };
            self.report.item("file", path, None, state);
        }
        Ok(())
    }

    /// An entry handed over to agent-harness-kit stays: a person put it there, the
    /// kit decides without the install, and its fallback needs only the binary.
    fn entries(&mut self) -> Result<(), String> {
        let want = desired(self.env, &self.lock.adapters)
            .map(|w| w.entries)
            .unwrap_or_default();
        for e in &self.lock.entries {
            let s = shared_settings(&self.env.root, &mut self.shared, &e.file)?;
            let ours = want.iter().find(|(f, w)| same(e, f, w));
            if ours.and_then(|(_, w)| settings::handover_in(&s.doc, w)) == Some(Ok(())) {
                self.report.handed_over(&e.file, &e.key());
                self.report.detail(Some(format!(
                    "{}; it is left in place, and to end its checks too, remove it from {} by hand",
                    settings::HANDED_OVER_DETAIL,
                    e.file
                )));
                continue;
            }
            let state = match settings::find(&s.doc, &e.event, &e.matcher, &e.handler) {
                None => "missing",
                Some(h) if lock::hash(&h.compact()) == e.hash => {
                    settings::remove(&mut s.doc, &e.event, &e.matcher, &e.handler);
                    past(self.dry_run, "removed", "would-remove")
                }
                Some(_) => {
                    self.kept = true;
                    "kept-modified"
                }
            };
            self.report.item("entry", &e.file, Some(&e.key()), state);
        }
        Ok(())
    }

    fn blocks(&mut self) -> Result<(), String> {
        for b in &self.lock.blocks {
            let text = read(&self.env.root, &b.file)?;
            let state = match text.as_deref().map(|t| (t, block::extract(t))) {
                None => "missing",
                Some((_, Err(_) | Ok(None))) => "missing",
                Some((t, Ok(Some(found)))) if lock::text_matches(&b.hash, found) => {
                    match block::remove(t) {
                        Ok(new) => self.block_writes.push((b.file.clone(), new)),
                        Err(m) => return Err(format!("{}: {m}", b.file)),
                    }
                    past(self.dry_run, "removed", "would-remove")
                }
                Some(_) => {
                    self.kept = true;
                    "kept-modified"
                }
            };
            self.report.item("block", &b.file, None, state);
        }
        Ok(())
    }

    fn changes(&self) -> Vec<Change> {
        let gone = |path: &String| (path.clone(), None);
        let mut out: Vec<Change> = self.deletes.iter().map(gone).collect();
        for (file, s) in self.shared.iter().filter(|(_, s)| s.text.is_some()) {
            // Nothing but what the install added: the file goes with it.
            let text = (!s.doc.is_empty_container()).then(|| settings_text(s));
            out.push((file.clone(), text));
        }
        for (file, text) in &self.block_writes {
            let text = (!text.trim().is_empty()).then(|| text.clone());
            out.push((file.clone(), text));
        }
        // The lock goes last.
        out.push(gone(&LOCK_PATH.to_string()));
        out
    }
}

// --------------------------------------------------------------- adapters

#[derive(serde::Serialize)]
struct AdapterEntry {
    name: String,
    description: String,
    provides: Vec<String>,
    settings_file: String,
    files: Vec<String>,
    requires_interpreters: Vec<String>,
    requires_env: Vec<String>,
}

#[derive(serde::Serialize)]
struct AdaptersReport {
    status: &'static str,
    bundle_version: &'static str,
    adapters: Vec<AdapterEntry>,
}

impl Report for AdaptersReport {
    fn notices(&self) -> &[Notice] {
        &[]
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

pub fn run_adapters() -> ExitCode {
    emit(&AdaptersReport {
        status: "ok",
        bundle_version: VERSION,
        adapters: bundle::ADAPTERS
            .iter()
            .map(|a| {
                let m = a.manifest();
                AdapterEntry {
                    name: m.name,
                    description: m.description,
                    provides: m.provides,
                    settings_file: m.settings_file,
                    files: a.files.iter().map(|(p, _)| p.to_string()).collect(),
                    requires_interpreters: m.requires.interpreters,
                    requires_env: m.requires.env,
                }
            })
            .collect(),
    })
}

#[derive(serde::Serialize)]
struct LimitsReport {
    status: &'static str,
    limits: BTreeMap<&'static str, u64>,
}

impl Report for LimitsReport {
    fn notices(&self) -> &[Notice] {
        &[]
    }
    fn exit_code(&self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

/// The effective `harness.limits`, which the translator reads before it scans
/// an MCP call (it never parses the configuration itself).
pub fn run_limits(config: Option<PathBuf>) -> ExitCode {
    match open(config) {
        Ok((env, _)) => emit(&LimitsReport {
            status: "ok",
            limits: env.limits().effective().into_iter().collect(),
        }),
        Err(m) => not_run(m),
    }
}

/// The hook entries the bundle and configuration want now, with the settings
/// file each belongs to, for the session-start check.
pub(crate) fn wanted_entries(
    root: &Path,
    config: &urzua_core::config::Config,
    adapters: &[String],
) -> Vec<(String, settings::Entry)> {
    let env = Env {
        root: root.to_path_buf(),
        types: declared_types(config),
        harness: config.harness.clone(),
    };
    desired(&env, adapters)
        .map(|want| want.entries)
        .unwrap_or_default()
}

/// The hash of each wanted hook entry, keyed by (settings file, entry key).
pub(crate) fn wanted_entry_hashes(
    wanted: &[(String, settings::Entry)],
) -> BTreeMap<(String, String), String> {
    wanted
        .iter()
        .map(|(file, e)| ((file.clone(), e.key()), e.hash()))
        .collect()
}

/// The adapters the lock names, for `doctor` and `session-start`.
pub(crate) fn installed_lock(root: &Path) -> Result<Option<Lock>, String> {
    read(root, LOCK_PATH)?.map(|t| Lock::parse(&t)).transpose()
}

pub(crate) fn engine_version() -> &'static str {
    VERSION
}

/// How serious one `doctor` finding about the harness is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    Ok,
    Warn,
}

/// What `urzua doctor` says about the `authority` table (`ADR-89` section 4):
/// what it enforces, what it cannot, and that the host's settings are the host's.
/// Said whenever the table is declared, so it never reads as more protection than
/// it is.
fn authority_checks(config: &urzua_core::config::Config) -> Vec<(Level, &'static str, String)> {
    let declared_empty = config
        .authority
        .as_ref()
        .is_some_and(|a| a.gates.is_empty());
    // `urzua init` writes how a later gate is read (`decider_table`, `waivable`)
    // before any decider or gate exists: a posture, not a gate that was forgotten.
    let posture_only = config
        .authority
        .as_ref()
        .is_some_and(|a| a.gates.is_empty() && a.deciders.is_empty());
    let mut out = vec![(
        if declared_empty && !posture_only {
            Level::Warn
        } else {
            Level::Ok
        },
        "authority-host",
        if posture_only {
            "authority declares how a gate will be read (decider_table, waivable) and no deciders or gates yet, which is what `urzua init` writes: no status move and no path is gated until a gate is added".to_string()
        } else if declared_empty {
            "authority is declared, no gates: no status move and no path is gated, so diff.decider-required has nothing to judge; add a gate or remove the section".to_string()
        } else {
            "authority is declared. The required status check, branch protection and any CODEOWNERS file are the host's settings, which urzua can neither read nor verify, so it does not claim them. Locally it refuses an agent's edit tools (a Bash command is reported, not stopped); in CI diff.decider-required proves authorship only, so with a single maintainer it cannot tell an agent acting under the maintainer's token from the maintainer (the accepted risk of ADR-89). A distinct agent identity, with CODEOWNERS on the protected paths and branch protection requiring the code owner, is a future option and is not configured here.".to_string()
        },
    )];
    let rule_on = config
        .rules
        .get(urzua_core::rules::RULE_DIFF_DECIDER_REQUIRED)
        .is_some_and(|s| s.level != urzua_core::config::RuleLevel::Off);
    let authority = config.authority.as_ref();
    let has_gates = authority.is_some_and(|a| !a.gates.is_empty());
    if let Some(table) = authority.and_then(|a| a.decider_table) {
        out.push((
            Level::Ok,
            "authority-decider-table",
            format!("authority.decider_table is '{}'", table.as_str()),
        ));
    } else if has_gates {
        out.push((
            Level::Warn,
            "authority-decider-table",
            "authority gates are declared but authority.decider_table is not, so the table is read from the pull request's own head and a pull request can add its author to a decider group in the same change; declare `decider_table: base` so who may decide is read from the base revision".to_string(),
        ));
    }
    if has_gates && authority.is_some_and(|a| a.waivable.is_none()) {
        out.push((
            Level::Warn,
            "authority-waivable",
            "authority gates are declared but authority.waivable is not, so a waiver record in the same pull request can silence diff.decider-required and a non-decider can accept a record; declare `waivable: never` (or `base`)".to_string(),
        ));
    } else if let Some(w) = authority.and_then(|a| a.waivable) {
        out.push((
            Level::Ok,
            "authority-waivable",
            format!("authority.waivable is '{}'", w.as_str()),
        ));
    }
    const CONFIG_FILE: &str = ".urzua/config.yaml";
    if has_gates
        && !authority.is_some_and(|a| {
            a.gates.iter().any(|g| {
                g.paths.iter().any(|e| {
                    urzua_core::rules::path_matches_entry(std::path::Path::new(CONFIG_FILE), e)
                })
            })
        })
    {
        out.push((
            Level::Warn,
            "authority-config-gated",
            format!("authority gates are declared but no path gate lists {CONFIG_FILE}, so a pull request can edit the configuration (exclude_files, dir, relation fields) and accept a record without a decider; add {CONFIG_FILE} to a path gate"),
        ));
    }
    if !rule_on && has_gates {
        out.push((
            Level::Warn,
            "authority-host",
            format!(
                "authority is declared but the rule {} is not enabled, so CI checks no gated change against it",
                urzua_core::rules::RULE_DIFF_DECIDER_REQUIRED
            ),
        ));
    }
    out
}

/// Whether the harness is installed and matches its lock.
fn installed_checks(env: &Env) -> Vec<(Level, &'static str, String)> {
    let mut out = Vec::new();
    match load_lock(env) {
        Err(m) => out.push((Level::Warn, "harness-installed", m)),
        Ok(None) => out.push((
            Level::Warn,
            "harness-installed",
            format!(
                "harness is declared but {LOCK_PATH} does not exist: run `urzua harness install`"
            ),
        )),
        Ok(Some(lock)) => {
            let report = status(env, &lock);
            let drifted: Vec<String> = report
                .items
                .iter()
                .filter(|i| !i.settled())
                .map(|i| {
                    format!(
                        "{} {} is {} ({})",
                        i.kind,
                        i.key.as_deref().unwrap_or(&i.path),
                        i.state,
                        i.detail.as_deref().unwrap_or(
                            "run `urzua harness status`; `urzua harness update` repairs it"
                        )
                    )
                })
                .collect();
            if drifted.is_empty() {
                out.push((
                    Level::Ok,
                    "harness-installed",
                    format!(
                        "the bundle ({}) is installed and matches its lock",
                        lock.bundle_version
                    ),
                ));
            }
            for d in drifted {
                out.push((Level::Warn, "harness-installed", d));
            }
        }
    }
    out
}

/// A hand-copied first-generation editor hook wired beside the bundle's.
fn legacy_hook_checks(env: &Env, adapters: &[String]) -> Vec<(Level, &'static str, String)> {
    let mut out = Vec::new();
    if let Ok(want) = desired(env, adapters) {
        let files: std::collections::BTreeSet<&String> =
            want.entries.iter().map(|(f, _)| f).collect();
        for file in files {
            if let Ok(s) = load_settings(&env.root, file) {
                let legacy = settings::legacy_commands(&s.doc);
                if !legacy.is_empty() {
                    out.push((
                        Level::Warn,
                        "harness-legacy-hook",
                        settings::legacy_warning(file, &legacy),
                    ));
                }
            }
        }
    }
    out
}

/// What `urzua doctor` reports about the harness, when `harness` is declared:
/// unknown keys, guardrails no adapter provides, whether and how well it is
/// installed, and the escape hatch of a guardrail set to `on_unjudged: deny`.
pub(crate) fn doctor_checks(
    root: &Path,
    config: &urzua_core::config::Config,
) -> Vec<(Level, &'static str, String)> {
    let mut out = Vec::new();
    if config.authority.is_some() {
        out.extend(authority_checks(config));
    }
    let Some(harness) = config.harness.clone() else {
        return out;
    };
    let env = Env {
        root: root.to_path_buf(),
        harness: Some(harness.clone()),
        types: declared_types(config),
    };
    let adapters = chosen_adapters(&env, None);
    let (unknown, unprovided) = harness_problems(&env, &adapters);
    if unknown.is_empty() {
        out.push((
            Level::Ok,
            "harness-config",
            format!(
                "harness is declared (adapters: {})",
                if adapters.is_empty() {
                    "none".to_string()
                } else {
                    adapters.join(", ")
                }
            ),
        ));
    }
    for p in unknown.into_iter().chain(unprovided) {
        out.push((Level::Warn, "harness-config", p));
    }
    for name in &adapters {
        if bundle::adapter(name).is_none() {
            out.push((Level::Warn, "harness-config", unknown_adapter(name)));
        }
    }
    // A harness block that declares no adapter, guardrail or instructions file
    // (only `outside_writes`, as `urzua init` writes) installs nothing, so a
    // missing lock is not a problem.
    if !(harness.adapters.is_empty()
        && harness.guardrails.is_empty()
        && harness.instructions_file.is_none())
    {
        out.extend(installed_checks(&env));
    }
    out.extend(legacy_hook_checks(&env, &adapters));
    for message in presence::leftovers(root, &adapters) {
        out.push((Level::Warn, "harness-leftover", message));
    }
    for name in &adapters {
        if let Some(r) = presence::registration(root, name) {
            // Project settings load only in a session opened in this
            // repository, so only the user's settings cover a gated edit from
            // a session opened anywhere else.
            let gated = harness.enabled("acceptance") || harness.enabled("protected-paths");
            let user_wide = r.user_wide;
            let project_plugin = r.plugin_enabled_in.is_some() && !user_wide;
            let mut message = format!("{name}: {} ({})", r.in_effect, r.note);
            if gated && project_plugin {
                message.push_str(&format!("; the plugin is enabled only in {}, which a session opened in a parent directory or in another repository does not read either, so enable it in the user's settings", r.plugin_enabled_in.as_deref().unwrap_or_default()));
            }
            out.push((
                if r.in_effect == "none" || (gated && !user_wide) {
                    Level::Warn
                } else {
                    Level::Ok
                },
                "harness-registration",
                message,
            ));
        }
    }
    if harness.any_enabled() && harness.outside_writes.is_none() {
        out.push((
            Level::Warn,
            "harness-outside-writes",
            "harness.outside_writes is not declared while guardrails are enabled, so an edit-tool write into a linked worktree of this repository (for example one at an older commit that holds no gates) is not judged by this repository's gates; set `outside_writes: shared` under harness (allow keeps today's behaviour, deny refuses any write outside the repository except under allow_paths)".to_string(),
        ));
    }
    for g in GUARDRAILS {
        if harness.enabled(g.name)
            && harness.on_unjudged(g.name) == urzua_core::harness::OnUnjudged::Deny
        {
            out.push((
                Level::Ok,
                "harness-escape-hatch",
                format!("{} is set to on_unjudged: deny, so an agent's edit is refused while it cannot judge; to repair it, a person edits outside the agent harness (a plain editor or a terminal), where no hook runs; the override of ADR-78 is not accepted for this verdict", g.name),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::version_is_older;

    #[test]
    fn versions_compare_as_numbers_not_as_text() {
        assert!(version_is_older("0.9.0", "0.10.0"));
        assert!(!version_is_older("0.10.0", "0.9.0"));
        assert!(version_is_older("0.3.0", "1.0.0"));
        assert!(version_is_older("1.2.9", "1.2.10"));
        assert!(!version_is_older("1.2.10", "1.2.9"));
        assert!(!version_is_older("1.2.3", "1.2.3"));
        assert!(version_is_older("1.2", "1.2.1"));
    }
}
