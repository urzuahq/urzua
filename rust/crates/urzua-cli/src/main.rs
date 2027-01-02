//! The `urzua` binary.
//!
//! Command surface per SPEC-0001. `check`, `explain`, `graph`, `new`,
//! `init` (adopt mode), `doctor`, `fix` (detect and apply), `migrate ids`,
//! `migrate schema --report`, and `export --format json` are implemented;
//! `migrate schema --assist-waivers`/`--apply`, `export --format agdr`, and
//! `import` still bail with "not implemented yet." Stdout is always JSON, on every implemented command --
//! no `--format` flag exists (ADR-0023).
//!
//! Implements: SPEC-0001, SPEC-0002, SPEC-0003

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::{Parser, Subcommand};
use urzua_core::report::FailureKind;
use urzua_core::report::{CouldNotRun, DetailValue, Notice, NoticeSeverity, Report};

mod base_config;
mod checked_write;
mod commands;
mod compact_json;
mod diff_scope;
mod discovery;
mod file_texts;
mod gate;
mod git_dir;
mod harness;
mod pins;
mod repo_path;
mod scope_cache;
mod session;

/// `Notice.subject` constants, one per emitter, matching `Finding.rule`'s
/// existing `const RULE_ID` convention (ADR-0046).
pub(crate) const NOTICE_IDENTITY: &str = "identity";
/// `check` count of the permanent waivers in effect, by category (`ADR-86`).
pub(crate) const NOTICE_PERMANENT_WAIVERS: &str = "permanent-waivers";
/// `init` notice that a type's records disagree on, or parse under none of,
/// the header shapes (`BUG-151`).
/// `check` notice that tracked records are missing from the working tree.
pub(crate) const NOTICE_MISSING_RECORD: &str = "missing-record";
/// A `--base` change made a directory that held records a submodule or a link.
pub(crate) const NOTICE_DIRECTORY_REPLACED: &str = "record-directory-replaced";
pub(crate) const NOTICE_HEADER_SHAPE: &str = "header-shape";
/// `init` warning that a proposed config leaves a command's rule set entirely
/// undeclared (`BUG-99`).
pub(crate) const NOTICE_RULE_APPLICABILITY: &str = "rule-applicability";
/// Any writing command's warning that a folder it wrote in was not synced (`BUG-328`).
const NOTICE_FOLDER_NOT_SYNCED: &str = "folder-not-synced";
/// Any writing command's note of the leftover temporary files it removed (`BUG-329`).
const NOTICE_TEMPORARY_REMOVED: &str = "temporary-removed";
/// `check` warning that git tracks a temporary file of a stopped command (`BUG-329`).
pub(crate) const NOTICE_TEMPORARY_TRACKED: &str = "temporary-tracked";

/// The one place every command prints (ADR-0046) -- printing is I/O, so this
/// lives here, not in `urzua-core::report` (which stays pure and defines
/// only the data shapes `Report` describes). Not a generic envelope around
/// the payload -- each `Report` stays its own real, fully-typed struct; this
/// just gives every one of them the same last step.
pub(crate) fn emit<T: Report>(report: &T) -> ExitCode {
    emit_as(report, Layout::Pretty)
}

/// [`emit`] with each array of scalars and each flat object on one line, for a
/// report an agent reads whole and for which line count is most of the bytes.
pub(crate) fn emit_compact<T: Report>(report: &T) -> ExitCode {
    emit_as(report, Layout::Inline)
}

/// [`emit`] with the whole report on one line.
pub(crate) fn emit_one_line<T: Report>(report: &T) -> ExitCode {
    emit_as(report, Layout::OneLine)
}

#[derive(Clone, Copy, PartialEq)]
enum Layout {
    Pretty,
    Inline,
    OneLine,
}

impl Layout {
    fn text<T: serde::Serialize>(self, value: &T) -> serde_json::Result<String> {
        match self {
            Layout::Pretty => serde_json::to_string_pretty(value),
            Layout::Inline => {
                serde_json::to_string_pretty(value).map(|t| compact_json::inline_flat(&t))
            }
            Layout::OneLine => serde_json::to_string(value),
        }
    }
}

/// Writes a report's text to stdout: the one place every command's report is
/// printed. A closed stdout (`urzua check | head -1`) must end the run
/// quietly, not panic (MILE-176), so the write result is dropped.
pub(crate) fn print_report(text: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout().lock(), "{}", escape_line_ends(text));
}

/// JSON leaves these three raw, and some readers end a line at each, so text
/// from a record could start a line of its own. They occur only inside JSON
/// strings, where the escape is the same value.
pub(crate) fn escape_line_ends(json: &str) -> String {
    json.replace('\u{85}', "\\u0085")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// [`emit`] for the verdict of `urzua harness run`, which prints no
/// `next_action` key (`MILE-372`); it keeps `schema_version`.
pub(crate) fn emit_verdict<T: Report>(report: &T) -> ExitCode {
    let text = serde_json::to_string_pretty(&WithSchemaVersion {
        report,
        schema_version: REPORT_SCHEMA_VERSION,
    })
    .unwrap_or_else(|e| could_not_serialise(&e));
    print_report(&text);
    report.exit_code()
}

#[derive(serde::Serialize)]
struct WithSchemaVersion<'a, T: serde::Serialize> {
    #[serde(flatten)]
    report: &'a T,
    schema_version: u32,
}

fn emit_as<T: Report>(report: &T, layout: Layout) -> ExitCode {
    let last: Vec<Notice> = temporaries_removed()
        .into_iter()
        .chain(folders_not_synced())
        .collect();
    let printed = if last.is_empty() {
        layout.text(&with_next_action(report))
    } else {
        with_notices(report, &last).and_then(|value| layout.text(&value))
    };
    let (text, code) = match printed {
        Ok(text) => (text, report.exit_code()),
        // A report that cannot be written as a JSON object (the two keys are
        // appended to it) is a could-not-run, never a panic.
        Err(e) => (could_not_serialise(&e), ExitCode::from(2)),
    };
    print_report(&text);
    code
}

/// Syncs the folders this command changed an entry of, and the notice naming the
/// ones of which any sync failed. The change is in place either way, so the
/// report and its exit code stand.
fn folders_not_synced() -> Option<Notice> {
    let failed = urzua_io::folders_not_synced();
    if failed.is_empty() {
        return None;
    }
    let named: Vec<String> = failed
        .iter()
        .map(|(folder, e)| format!("{} ({e})", folder.display()))
        .collect();
    Some(Notice {
        severity: NoticeSeverity::Warning,
        subject: NOTICE_FOLDER_NOT_SYNCED.to_string(),
        message: format!(
            "the files this command wrote are in place, but these folders could not be synced to disk: {}; a power cut soon after could bring the old files back, so if there is one, look for the change with `git status` and run the command again if it is missing",
            named.join(", ")
        ),
        detail: Some(std::collections::BTreeMap::from([(
            "folders".to_string(),
            DetailValue::List(failed.iter().map(|(f, _)| f.display().to_string()).collect()),
        )])),
    })
}

/// The notice naming the temporary files of a stopped command that this one removed.
fn temporaries_removed() -> Option<Notice> {
    let removed: Vec<String> = urzua_io::tidied()
        .iter()
        .map(|p| p.display().to_string())
        .collect();
    (!removed.is_empty()).then(|| Notice {
        severity: NoticeSeverity::Info,
        subject: NOTICE_TEMPORARY_REMOVED.to_string(),
        message: format!(
            "removed {} temporary file(s) that a stopped urzua command had left: {}",
            removed.len(),
            removed.join(", ")
        ),
        detail: Some(std::collections::BTreeMap::from([(
            "files".to_string(),
            DetailValue::List(removed),
        )])),
    })
}

/// `report` with `last` after its own notices. It goes through a `Value`, which
/// sorts the keys: these are known only after the report is built.
fn with_notices<T: Report>(report: &T, last: &[Notice]) -> serde_json::Result<serde_json::Value> {
    let mut value = serde_json::to_value(with_next_action(report))?;
    if let Some(keys) = value.as_object_mut() {
        if let Some(notices) = keys
            .entry("notices")
            .or_insert_with(|| serde_json::json!([]))
            .as_array_mut()
        {
            for notice in last {
                notices.push(serde_json::to_value(notice)?);
            }
        }
    }
    Ok(value)
}

fn could_not_serialise(e: &serde_json::Error) -> String {
    let failure = CouldNotRun::new(
        FailureKind::Internal,
        format!("could not serialise the report: {e}"),
    );
    serde_json::to_string_pretty(&with_next_action(&failure)).unwrap_or_default()
}

/// The shape of every report's existing keys (`ADR-108`): raised only when one
/// of them changes meaning, never for a key added.
pub(crate) const REPORT_SCHEMA_VERSION: u32 = 1;

/// A report with the two `MILE-72` keys after its own, always present and
/// `null` when the report has no next action, and `schema_version`.
/// Serialised straight from the report, never through a `Value`, so the
/// report's own key order (and its hand-ordered maps) is untouched. `flatten`
/// is safe here where `ADR-46` ruled it out for an envelope: no report
/// declares any of these keys itself.
#[derive(serde::Serialize)]
struct WithNextAction<'a, T: serde::Serialize> {
    #[serde(flatten)]
    report: &'a T,
    schema_version: u32,
    next_action: Option<String>,
    next_action_argv: Option<Vec<String>>,
    next_action_reason: Option<String>,
    next_action_inputs: Vec<urzua_core::report::ActionInput>,
}

fn with_next_action<T: urzua_core::report::Report>(report: &T) -> WithNextAction<'_, T> {
    let next = report.next_action();
    WithNextAction {
        report,
        schema_version: REPORT_SCHEMA_VERSION,
        next_action: next.as_ref().map(urzua_core::report::NextAction::command),
        next_action_argv: next.as_ref().map(|n| n.argv.clone()),
        next_action_reason: next.as_ref().map(|n| n.reason.clone()),
        next_action_inputs: next.map(|n| n.inputs).unwrap_or_default(),
    }
}

/// A report as JSON with the two `MILE-72` keys and `schema_version`. The one
/// serialisation every command and `urzua mcp` goes through.
pub(crate) fn report_value<T: urzua_core::report::Report>(
    report: &T,
) -> Result<serde_json::Value, String> {
    serde_json::to_value(with_next_action(report))
        .map_err(|e| format!("could not serialise the report: {e}"))
}

/// The evaluation date this run compared against, for a report's `as_of`.
pub(crate) fn as_of() -> urzua_core::report::AsOf {
    urzua_core::report::AsOf {
        date: urzua_io::today(),
        source: match urzua_io::as_of_source() {
            urzua_io::AsOfSource::Flag => urzua_core::report::AsOfSourceKind::Flag,
            urzua_io::AsOfSource::Clock => urzua_core::report::AsOfSourceKind::Clock,
        },
    }
}

/// `--fail-on`'s values; mapped onto core's `FailOn`, which stays free of clap.
#[derive(Clone, Copy, clap::ValueEnum)]
enum FailOnArg {
    Error,
    Warning,
}

impl From<FailOnArg> for urzua_core::config::FailOn {
    fn from(arg: FailOnArg) -> Self {
        match arg {
            FailOnArg::Error => Self::Error,
            FailOnArg::Warning => Self::Warning,
        }
    }
}

/// `--form`'s values; mapped onto core's `ReportForm`, which stays free of clap.
#[derive(Clone, Copy, clap::ValueEnum)]
enum FormArg {
    Full,
    Compact,
}

impl From<FormArg> for urzua_core::config::ReportForm {
    fn from(arg: FormArg) -> Self {
        match arg {
            FormArg::Full => Self::Full,
            FormArg::Compact => Self::Compact,
        }
    }
}

#[derive(Parser)]
#[command(
    name = "urzua",
    about = "The governance engine for coding agents: decisions, who accepted them and their evidence are records in your repository, checked against the rules you declared, with the same answer for the same records. It checks that a change's evidence exists and is linked, not that the code is right.",
    version
)]
struct Cli {
    /// Path to .urzua/config.yaml. Defaults to the nearest one at or above the cwd.
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    /// Evaluate every date comparison (waiver expiry, claim age, status
    /// expiry) as of this UTC date, `YYYY-MM-DD`, instead of today. Echoed in
    /// the report's `as_of`. Accepted by the read-only modes of `check`, `fix`,
    /// `reverify` and `waive`; refused with `--apply`, where it would
    /// write a revision row with a false date, and by commands that compare
    /// no dates.
    #[arg(long, global = true, value_name = "YYYY-MM-DD")]
    as_of: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a record with a stable ID assigned. Never asks you to pick a number.
    ///
    /// The number skips past any already used on a local branch or remote-tracking ref
    /// (named in the JSON `skipped` field, not on stderr). Refs never fetched into this clone are invisible: `git fetch` first.
    New {
        /// Record type, as configured in .urzua/config.yaml (e.g. adr, rfc, spec).
        record_type: String,
        /// The record's title, written into its heading and filename.
        #[arg(value_parser = filled)]
        title: Option<String>,
        /// The author named in the record; defaults to the git identity.
        #[arg(long, value_parser = filled)]
        by: Option<String>,
        /// The folder to write the record into: one of the type's directories, or
        /// a folder beneath one when the type is declared `recursive`. Defaults to
        /// the type's `dir`.
        #[arg(long = "in", value_name = "FOLDER")]
        folder: Option<PathBuf>,
        /// The record's name, for a type whose id is its name (`identity: {from:
        /// name}`): lowercase letters, digits and hyphens. Defaults to a name
        /// derived from the title; agents should always pass it.
        #[arg(long, value_parser = filled)]
        name: Option<String>,
    },

    /// Draft one pending waiver per rule and file for the current findings.
    ///
    /// Runs `check` in process and previews the waivers it would write; `--apply`
    /// writes them. A draft carries a pending Reason and no Expires, so it suppresses
    /// nothing until a person fills it in. Exit 0 when it ran, 2 when it could not.
    Waive(commands::waive::WaiveArgs),

    /// Validate records. Non-zero exit on error.
    ///
    /// Reports files examined and rules executed: a check that found nothing
    /// must be distinguishable from a check that ran on nothing. Stdout is
    /// always the JSON report (ADR-0023) -- an agent piping it never has to
    /// know to ask.
    ///
    /// `--base <ref>` reports on only the records changed since the merge base of `<ref>` and
    /// HEAD (staged and unstaged edits included), and says so in `scope.source` and `scope.base`.
    /// Unchanged records that refer to a changed or deleted one are reported too, and references
    /// still resolve against the whole tracked corpus.
    Check {
        /// Report on records changed against this ref, plus unchanged records that refer to them.
        #[arg(long)]
        base: Option<String>,
        /// The lowest finding severity that makes the command exit 1,
        /// overriding the configuration's `fail_on`. The JSON is unchanged.
        #[arg(long, value_enum)]
        fail_on: Option<FailOnArg>,
        /// The form of the JSON report, overriding the configuration's
        /// `check.form`: `full`, or `compact` for one line with the findings
        /// that block first and the rules, notices and waived findings as
        /// counts. The exit code is the same.
        #[arg(long, value_enum)]
        form: Option<FormArg>,
        /// Read proposed content for this one record path from stdin and judge it
        /// against every enabled rule without writing; the path need not exist
        /// yet. Reports on that record only (`scope.source` is `stdin`). For an
        /// editor hook. Cannot be combined with PATHS or --base.
        #[arg(long, value_name = "PATH", conflicts_with_all = ["paths", "base", "actors"])]
        stdin_path: Option<PathBuf>,
        /// With --stdin-path: judge the proposal against this commit (a branch,
        /// tag or commit id). The configuration, the `authority` table, the
        /// record's previous version and every record it links to are read from
        /// that commit, never from the work tree; `scope.at` names the commit.
        /// Cannot be combined with --config.
        #[arg(long, value_name = "REV")]
        at: Option<String>,
        /// Run only these declared rules (comma-separated ids). Narrows what
        /// runs and never enables a rule; an id the configuration does not
        /// declare is an error (exit 2). The report names the filter in
        /// `rules_selected` and omits the other rules from `rules_executed`.
        #[arg(long, value_delimiter = ',', value_name = "ID")]
        rules: Vec<String>,
        /// A JSON file of the identities the host supplied for a `--base` run:
        /// `{"schema": 1, "pr_author": LOGIN, "approvers": [LOGIN, ...]}`, which
        /// the gate action writes from the GitHub API. Read by
        /// `diff.decider-required`; never fetched. Cannot be combined with
        /// --stdin-path.
        #[arg(long, value_name = "FILE")]
        actors: Option<PathBuf>,
        /// Marks a --base run that should have an actors file (a pull-request
        /// run): under `require_evidence: expected` a gated change with no
        /// --actors file is then reported at the rule's level, not as info.
        #[arg(long)]
        actors_expected: bool,
        /// Record files or directories to check; with none, every governed record.
        paths: Vec<PathBuf>,
    },

    /// Which records govern `path` -- every record whose `Realized-by`
    /// names it as evidence (ADR-0024). With `--rule <rule-id>`, what one rule
    /// is instead: its scope, the level this repository sets, its severity
    /// floor and waivable flag, its options with their current values, its
    /// action variants, its population unit and its spec (ADR-96).
    /// With `--types`, a summary of every record type the configuration
    /// declares; `--types --full` and `--type <name>` give every declaration
    /// (fields, values, references, states, conditions, gates, the command that
    /// creates one), each entry with the key path and line it was read from.
    /// It does not say which rules apply to a type, nor whether a declared
    /// condition is enforced: `urzua check` reports what ran.
    #[command(
        override_usage = "urzua explain <PATH>\n       urzua explain --rule <RULE_ID>\n       urzua explain --types [--full]\n       urzua explain --type <TYPE>"
    )]
    Explain {
        /// A file, directory, glob or `path#scope`. Always a path, even when
        /// it spells a rule id; use `--rule` for a rule. Required unless
        /// `--rule`, `--types`, `--type` or `--full` is given.
        #[arg(
            required_unless_present_any = ["rule", "types", "record_type", "full"],
            conflicts_with_all = ["rule", "types", "record_type"]
        )]
        path: Option<String>,
        /// A rule id, as `urzua rules` lists them.
        #[arg(long, value_name = "RULE_ID", conflicts_with_all = ["types", "record_type"])]
        rule: Option<String>,
        /// Every record type the configuration declares, one compact entry each.
        #[arg(long, conflicts_with = "record_type")]
        types: bool,
        /// With `--types`: every type's full declaration, the rules set in the
        /// configuration as written under `rules:`, the path gates, and the
        /// repository's own settings.
        #[arg(long, conflicts_with_all = ["path", "rule", "record_type"], requires = "types")]
        full: bool,
        /// One declared record type.
        #[arg(long = "type", value_name = "TYPE")]
        record_type: Option<String>,
    },

    /// The full record-relationship graph: every `Implements`/
    /// `Derives-from`/`Supersedes` edge, as data (ADR-0024).
    Graph,

    /// Serve the corpus to an agent over the Model Context Protocol, read-only (`SPEC-26`).
    ///
    /// Speaks newline-delimited JSON-RPC on stdin and stdout until stdin closes; stdout
    /// carries protocol frames and nothing else. Tools: `urzua_check` and
    /// `urzua_list_records`. No tool writes. Register it in your agent's MCP
    /// configuration with `command: urzua`, `args: [mcp]`; `harness install` does not.
    Mcp {
        /// The repository to serve. Defaults to the repository holding the current directory.
        #[arg(long)]
        root: Option<PathBuf>,
    },

    /// One page showing every record, laid out only from the configuration.
    ///
    /// Writes one self-contained HTML file (no network request, no build step)
    /// and prints a JSON answer naming it; stdout stays JSON. With `--serve` it
    /// answers the same page at a local address (127.0.0.1 only, GET only),
    /// re-reading the records on each request, until interrupted. Build any
    /// other view from `urzua export --format json`.
    Board {
        /// Read the records and the configuration from git objects at this
        /// revision instead of the working tree; with `--serve`, resolved again
        /// on every request. urzua never fetches.
        #[arg(long = "ref", value_name = "REV", conflicts_with = "prompt")]
        at: Option<String>,
        /// Where to write the file. Default `.urzua/cache/board.html`.
        #[arg(long, value_name = "PATH", conflicts_with_all = ["serve", "prompt"])]
        out: Option<PathBuf>,
        /// Print, in a JSON answer, the text to give a coding agent to build a
        /// custom view from `urzua export --format json`, written from this
        /// repository's configuration. Writes no file.
        #[arg(long, conflicts_with = "serve")]
        prompt: bool,
        /// Serve the page at 127.0.0.1 instead of writing a file, until interrupted.
        #[arg(long)]
        serve: bool,
        /// With `--serve`: the port to listen on. 0, the default, takes a free one.
        #[arg(
            long,
            requires = "serve",
            conflicts_with = "prompt",
            default_value_t = 0
        )]
        port: u16,
        /// With `--serve`: a `Host` name to answer besides `localhost` and
        /// `127.0.0.1` (any port); a request for another name gets 403. Give it
        /// once per name, whenever a proxy with a known name fronts the server.
        #[arg(
            long = "allowed-host",
            value_name = "NAME",
            requires = "serve",
            conflicts_with = "prompt"
        )]
        allowed_hosts: Vec<String>,
    },

    /// The order of work, computed from the records: waves, the ready set, the
    /// critical path, what each record blocks and a grouping (ADR-82).
    ///
    /// One graph over the sequencing pairs `roadmap.pairs` declares. Read-only;
    /// nothing is stored. A repository that declares none gets a note saying
    /// there is no roadmap, not an empty one.
    ///
    /// `--format html` draws the roadmap as one page (waves, the ready set by
    /// group, the critical path, what is blocked, and each declared target with
    /// a past-due one marked) instead of JSON, which stays the default. It is
    /// written to `--out` (default `.urzua/cache/roadmap.html`), or answered at
    /// 127.0.0.1 with `--serve`, as `urzua board` does. Stdout stays JSON.
    Roadmap {
        /// Another repository to merge in, read under its own configuration;
        /// repeatable. Each is named by its directory, every record id is
        /// qualified `<name>:<id>`, and a dependency written `<name>:<id>`
        /// resolves to that repository's record (`RFC-50`). The current
        /// repository is always read.
        #[arg(long = "repo", value_name = "PATH")]
        repos: Vec<PathBuf>,
        /// Read the records and the configuration from git objects at this
        /// revision instead of the working tree; with `--serve`, resolved again
        /// on every request. urzua never fetches. Excludes `--repo`.
        #[arg(long = "ref", value_name = "REV", conflicts_with = "repos")]
        at: Option<String>,
        /// The output format. JSON, the default, prints the roadmap; `html`
        /// writes or serves the page.
        #[arg(long, value_enum)]
        format: Option<RoadmapFormat>,
        /// With `--format html`: where to write the page. Default
        /// `.urzua/cache/roadmap.html`.
        #[arg(
            long,
            value_name = "PATH",
            requires = "format",
            conflicts_with = "serve"
        )]
        out: Option<PathBuf>,
        /// With `--format html`: serve the page at 127.0.0.1 instead of writing
        /// a file, until interrupted.
        #[arg(long, requires = "format")]
        serve: bool,
        /// With `--serve`: the port to listen on. 0, the default, takes a free one.
        #[arg(long, requires = "serve", default_value_t = 0)]
        port: u16,
        /// With `--serve`: a `Host` name to answer besides `localhost` and
        /// `127.0.0.1` (any port); a request for another name gets 403.
        #[arg(long = "allowed-host", value_name = "NAME", requires = "serve")]
        allowed_hosts: Vec<String>,
    },

    /// Migrate the corpus itself: identifiers, or field-schema rollout.
    Migrate {
        #[command(subcommand)]
        target: MigrateTarget,
    },

    /// Emit records in another format. `--format json` is implemented; `agdr`
    /// is not. The format must be named: there is no default.
    Export {
        /// The format to write.
        #[arg(long, value_enum, required = true)]
        format: ExportFormat,
        /// Leave each record's `raw_text` out. The header, sections and every
        /// derived key stay; the text is most of a large export.
        #[arg(long)]
        no_raw_text: bool,
        /// Leave out every record's text: `raw_text` and each section's
        /// `content`. Names, headings, lines, counts and items stay.
        #[arg(long)]
        no_text: bool,
        /// Skip the per-item evaluation of declared checklists (`items` in the
        /// sections), which judges each item's evidence against the tree.
        #[arg(long)]
        no_checklist_items: bool,
    },

    /// Read records from another format. Not implemented yet. The format must
    /// be named: there is no default.
    Import {
        /// The format to read.
        #[arg(long, value_enum, required = true)]
        format: ExportFormat,
        /// The files to read.
        paths: Vec<PathBuf>,
    },

    /// Adopt an existing corpus: propose and write `.urzua/config.yaml` from
    /// what's already there. Never clobbers, always idempotent, `--dry-run`
    /// prints the config the real run would write. Stable-ID backfill is a separate
    /// step: `migrate ids`.
    ///
    /// With no records yet, `--types adr,rfc,spec,prd,milestone` selects built-in profiles
    /// (written out as visible config, with a starter template each) instead of
    /// adopting; `--dir` sets the layout root (default `docs`). In a repository with
    /// no record directory, `init` without `--types` refuses and suggests it.
    Init {
        /// Print the configuration the run would write, and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Record types to govern from built-in profiles: adr, rfc, spec, prd, milestone, skill, command.
        #[arg(long, value_delimiter = ',')]
        types: Vec<String>,
        /// Layout root for `--types`: each type lives in `<dir>/<type>`.
        #[arg(long)]
        dir: Option<PathBuf>,
    },

    /// Install and run the agent harness bundle: hook entries, a translator for
    /// the agent, and the guardrail cores they call (`ADR-89`).
    ///
    /// The bundle is embedded in this binary and versioned with it. `install`
    /// writes it and `.urzua/harness.lock`; `status` compares the lock with the
    /// files (exit 1 on drift); `update` rewrites files a person has not changed;
    /// `uninstall` removes what the lock says is unchanged. `run` is what the
    /// agent's hooks call: it reads a neutral request on stdin and prints a
    /// verdict. Nothing is enabled unless `harness.guardrails` names it.
    Harness {
        #[command(subcommand)]
        target: HarnessTarget,
    },

    /// Judge a proposed edit: one judge query (the agent CLI contract's
    /// RFC-7) on stdin, one judge report on stdout with a verdict of allow, ask
    /// or refuse, the editor hook's own (`MILE-431`). Read-only: an override
    /// is refused. Exit 0 allow, 1 ask or refuse, 2 not run.
    Judge,

    /// Wire the pre-commit and pre-push git hooks `doctor` asks for (`ADR-71`).
    ///
    /// Finds where the hooks live (`.git/hooks`, `core.hooksPath`, husky, the
    /// pre-commit framework) and adds a marked block that runs `urzua hooks
    /// run <hook>`; `hooks.pre-commit` and `hooks.pre-push` in the
    /// configuration name what each runs. Never replaces a hook it did not
    /// write; `uninstall` removes only its block.
    Hooks {
        #[command(subcommand)]
        target: HooksTarget,
    },

    /// What a caller needs to invoke urzua, as one JSON object: every command
    /// with its arguments, profile and whether it is safe, the environment
    /// variables and the configuration file it reads. Not a report: no
    /// `status`, exit 0.
    Describe,

    /// Report on the tool's own configuration and invocation health: is
    /// there a config, does it parse, is it wired into a real gate. An
    /// unrecognized config key is an error here, not a warning.
    Doctor,

    /// The complete, current rule set this build ships, with each rule's
    /// description. Reads no config -- what the binary supports, not what
    /// any one repository enabled.
    Rules,

    /// Regenerate the declared index artifacts (`index.freshness`'s
    /// `indexes`) from the records. Detect mode by default: reports which
    /// artifacts differ and writes nothing; `--apply` writes them.
    Index {
        /// Write the artifacts that differ. Without it nothing is written.
        #[arg(long)]
        apply: bool,
    },

    /// Maintain the committed snapshot of issue and pull request numbers that
    /// `citation.issue-exists` checks citations against.
    Refs {
        #[command(subcommand)]
        target: RefsTarget,
    },

    /// Detect fields whose stated value disagrees with what the tool
    /// computes from evidence (ADR-0015), and write the computed value back
    /// with --apply. Read-only by default. It repairs `Embodiment` (tier 1),
    /// the `Status` the delivery evidence implies, and the missing inverse of
    /// a relation (tier 2); `--tier` accepts only 1. Other modes: `--rebaseline`
    /// re-pins stale evidence pins, `--pin` pins evidence with an attributed
    /// row, `--conflicts` resolves records a merge left unmerged, and
    /// `--from-commit` adds the evidence a commit's closing trailers imply.
    Fix {
        /// Examine and repair only these records: a record file, or a
        /// directory holding records. A path that matches no record is
        /// reported as a failure. With none, the whole corpus.
        paths: Vec<PathBuf>,
        /// Read proposed content for this one record path from stdin and
        /// judge it without writing; the path need not exist yet. Drift is
        /// computed for that record only. For an editor hook. Cannot be
        /// combined with PATHS or any apply flag.
        #[arg(
            long,
            value_name = "PATH",
            conflicts_with_all = ["paths", "apply", "ids", "by", "force"]
        )]
        stdin_path: Option<PathBuf>,
        /// The drift tier to compute; only 1 is accepted. The one built tier-2
        /// repair, the missing inverse of a relation, runs in every run.
        #[arg(long, default_value_t = 1)]
        tier: u8,
        /// Write the computed values back. Requires --ids or --force, and
        /// an identity (--by, or resolved from gh/git config). Every write
        /// appends a structural revision-log entry (ADR-0014) -- a record
        /// with no Revision log section is refused, never silently skipped.
        #[arg(long, conflicts_with = "as_of")]
        apply: bool,
        /// The records to repair: repo-relative paths, comma-separated.
        #[arg(long, value_delimiter = ',')]
        ids: Vec<String>,
        /// The person the revision row names; defaults to the gh or git identity.
        #[arg(long, requires = "apply", value_parser = filled)]
        by: Option<String>,
        /// Who ran the command: `agent` or `human`. Recorded in the revision
        /// row beside the identity source (`ADR-89`); a run without it records
        /// `unspecified`. The caller's claim, not proof.
        #[arg(long, value_enum, requires = "apply")]
        actor: Option<ActorArg>,
        /// Apply to every detected repair, bypassing --ids. Never the
        /// default.
        #[arg(long, requires = "apply")]
        force: bool,
        /// Re-pin stale `@sha256:` evidence pins instead of the repairs
        /// above (`MILE-181`). Without --apply it lists each stale pin
        /// with its recorded and current hash; with --apply and --ids (or
        /// --force), --by and --reason it rewrites those records' pins and
        /// appends an attributed revision row.
        #[arg(long, conflicts_with = "stdin_path")]
        rebaseline: bool,
        /// Resolve the records a merge or rebase left unmerged (`MILE-284`).
        /// Without --apply it lists each by kind of conflict, resolvable or
        /// refused with the reason; with --apply and --ids (or --force) and an
        /// identity it writes the resolvable ones. Kind `pin`: the sides differ
        /// only in evidence pins, the version and appended revision-log rows.
        /// It never stages: `git add` the records it resolved.
        #[arg(long, conflicts_with_all = ["rebaseline", "stdin_path", "reason", "paths"])]
        conflicts: bool,
        /// Why the evidence still holds, recorded in the revision row.
        /// Required by --rebaseline --apply and --pin --apply.
        #[arg(long, value_parser = filled)]
        reason: Option<String>,
        /// Pin evidence with an attributed row: without --replace or --remove,
        /// give every unpinned `code:` and `test:` locator of the --ids records,
        /// and one of each category `embodiment.tiers` declares, its first pin.
        /// Without --apply it lists what it would pin.
        #[arg(
            long,
            conflicts_with_all = ["rebaseline", "conflicts", "stdin_path", "force", "paths"]
        )]
        pin: bool,
        /// With --pin: move a pin to another locator, `OLD=NEW` (a new scope, a
        /// renamed file), hashing NEW now.
        #[arg(long, value_name = "OLD=NEW", requires = "pin")]
        replace: Option<String>,
        /// With --pin: remove the pinned locator OLD from the evidence.
        #[arg(long, value_name = "OLD", requires = "pin")]
        remove: Option<String>,
        /// With --rebaseline or --pin: the ref whose merge base with HEAD is
        /// read before a revision log is created, so a log deleted on the
        /// branch is restored, not replaced (default origin/HEAD).
        #[arg(long, value_name = "REF")]
        base: Option<String>,
        /// Add and pin the evidence a commit's closing trailers imply: for each
        /// record a declared trailer (`claim.status-agreement`'s `trailers`)
        /// names, the files the commit changed that
        /// `embodiment.back-pointer-resolution` classes as code or test become
        /// `code:` and `test:` locators on its evidence field, pinned with the
        /// `--pin` row. Without --apply it lists them; with it, --reason is
        /// required. Never changes a `Status`.
        #[arg(long, value_name = "REV")]
        from_commit: Option<String>,
    },

    /// Renew an expired claim (`ADR-97`): re-resolve and re-hash every
    /// locator, refuse changed evidence, pin `code:` and `test:` locators that
    /// have no pin, and record who renewed it and why. Read only by default;
    /// `--apply` writes. A changed pin is `fix --rebaseline`'s; `--pin-only`
    /// pins the unpinned locators and renews nothing.
    Reverify {
        /// Review (and, with --apply, renew) these records: repo-relative
        /// paths. With none, the records whose claim has expired (or, with
        /// --pin-only, those with an unpinned locator to pin).
        #[arg(long, value_delimiter = ',')]
        ids: Vec<String>,
        /// Write the renewal. Requires --ids or --force, --reason, and an
        /// identity (--by, or resolved from gh/git config). At most
        /// `max_batch` records, every row carrying the same reason.
        #[arg(long, conflicts_with = "as_of")]
        apply: bool,
        /// Pin the unpinned `code:` and `test:` locators and set no date: the
        /// attested way to pin a corpus, or a drifted unpinned locator.
        #[arg(long)]
        pin_only: bool,
        /// The person the revision row names; defaults to the gh or git identity.
        #[arg(long, requires = "apply", value_parser = filled)]
        by: Option<String>,
        /// Who ran the command: `agent` or `human`; refused as `agent` where
        /// the period's level is error. The caller's claim, not proof.
        #[arg(long, value_enum, requires = "apply")]
        actor: Option<ActorArg>,
        /// Select what the mode finds instead of naming records. Refused when
        /// it selects more than one record: a batch is named, never swept up.
        #[arg(long, requires = "apply")]
        force: bool,
        /// What you checked, recorded in every row. Required by --apply: one
        /// line, without `|`.
        #[arg(long, requires = "apply", value_parser = filled)]
        reason: Option<String>,
    },

    /// Record that one record replaced another (`ADR-117`): `urzua supersede
    /// <OLD> --with <NEW>` lists what is missing, and `--apply --reason` writes
    /// it on both records or neither, with a revision row on each.
    ///
    /// While NEW is a proposal only NEW is written: it names OLD. Once NEW is
    /// accepted the same command puts the link on OLD and moves OLD to the status
    /// its type declares as `statuses.superseded`. A second run changes nothing.
    /// That one decision replaces another is a person's call: an agent applies
    /// it only when that person asked, with their words as the reason.
    Supersede(commands::supersede::SupersedeArgs),
}

#[derive(Subcommand)]
enum HooksTarget {
    /// Write or extend the pre-commit and pre-push hooks so they run urzua.
    /// Refuses (exit 2, nothing written) a hook it cannot extend safely, and
    /// names the line to add instead.
    Install {
        /// List what would change and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// With the pre-commit framework, append the urzua stanza to
        /// `.pre-commit-config.yaml` instead of only printing it.
        #[arg(long)]
        write_config: bool,
        /// Who runs this: a file under a path gate is changed only with `human` and
        /// a login `gh` verifies that is in the gate's group.
        #[arg(long)]
        actor: Option<ActorArg>,
    },
    /// Report whether each hook runs urzua. Exit 1 when one does not.
    Status,
    /// Remove the marked block, and a hook file that held nothing else.
    Uninstall {
        /// List what would change and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Who runs this: a file under a path gate is changed only with `human` and
        /// a login `gh` verifies that is in the gate's group.
        #[arg(long)]
        actor: Option<ActorArg>,
    },
    /// Prove a hook reaches urzua by running it: without `--run`, say what would
    /// run; with it, run each hook once as git would (for real: its other
    /// commands take effect) and report `reached`. Exit 1 when one does not.
    Verify {
        /// `pre-commit` or `pre-push`; both when left out.
        hook: Option<String>,
        /// Run the hooks, for real: urzua's check and everything else in them.
        #[arg(long)]
        run: bool,
        /// With `--run`, also run hooks from a `core.hooksPath` outside the
        /// repository, when that is where git runs them from.
        #[arg(long)]
        allow_outside: bool,
    },
    /// Run what the configuration names for a hook, summarised on stderr: what
    /// the installed hooks call.
    Run {
        /// `pre-commit` or `pre-push`.
        hook: String,
    },
}

#[derive(Subcommand)]
enum HarnessTarget {
    /// Write the bundle's files for an adapter, merge its hook entries into the
    /// agent's project settings, write the marked block into the instructions
    /// file `harness.instructions_file` names, and write `.urzua/harness.lock`.
    /// Never overwrites a file that differs; refuses a settings file it cannot
    /// merge into (exit 2).
    Install {
        /// The adapter to install. Defaults to `harness.adapters`.
        #[arg(long)]
        adapter: Option<String>,
        /// List what would change and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Who runs this: a file under a path gate is changed only with `human` and
        /// a login `gh` verifies that is in the gate's group.
        #[arg(long)]
        actor: Option<ActorArg>,
    },
    /// Compare the lock with the files, the hook entries, the instructions
    /// block and the binary: missing, modified and out-of-date. Exit 1 on any.
    Status,
    /// Rewrite the files whose hash still matches the lock; report a file a
    /// person changed and leave it unless `--force`.
    Update {
        /// Also rewrite the files a person changed.
        #[arg(long)]
        force: bool,
        /// List what would change and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Who runs this: a file under a path gate is changed only with `human` and
        /// a login `gh` verifies that is in the gate's group.
        #[arg(long)]
        actor: Option<ActorArg>,
    },
    /// Remove the files whose hash matches the lock, take the hook entries and
    /// the marked block out of the shared files, report what a person changed
    /// and leave it, and delete the lock last.
    Uninstall {
        /// List what would change and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Who runs this: a file under a path gate is changed only with `human` and
        /// a login `gh` verifies that is in the gate's group.
        #[arg(long)]
        actor: Option<ActorArg>,
    },
    /// List the adapters this binary embeds.
    Adapters,
    /// Print the effective `harness.limits` of the configuration: every key,
    /// declared or built in.
    Limits,
    /// The agent's hook command: read the agent's hook event on stdin, judge it
    /// with the guardrail core, and print the agent's hook output. Always exits
    /// 0 once it has read the event; what it prints is the decision.
    Hook {
        /// The adapter that reads the event (`urzua harness adapters`).
        adapter: String,
        /// `edit`, `post-command` or `session-start`.
        event: String,
    },
    /// The shared steps of the generated drafting and lifecycle commands:
    /// `new <type> <title>`, `finish <record>`, `amend-finish <record>`,
    /// `repin <record> <reason>`, `reverify <record> <reason>`, `done <record>`.
    /// A drafting step may fill only what the scaffold left empty; an
    /// amendment may only add.
    Record {
        /// The step to run: `new`, `finish`, `amend-finish`, `repin`, `reverify` or `done`.
        step: String,
        /// The step's own arguments, such as the record and the reason.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run a guardrail core: a neutral request on stdin, a verdict on stdout.
    Run {
        #[command(subcommand)]
        event: HarnessRun,
    },
}

#[derive(Subcommand)]
enum HarnessRun {
    /// Judge a proposed edit to a record (the editor hook).
    Edit,
    /// Check, at the start of a session, that the harness can do its job.
    SessionStart,
    /// After a shell command, run `check` on the records git shows as changed
    /// and report; never blocks.
    PostCommand,
    /// Before the agent asks the person a question: refuse an urzua approval
    /// question whose input already carries answers or whose wording differs.
    Question,
    /// After the person answered a question: record an approval of a gated move.
    Answer,
}

#[derive(Subcommand)]
enum RefsTarget {
    /// Fetch every issue and pull request number of the declared repository
    /// from the GitHub REST API and rewrite the snapshot file.
    ///
    /// The only command that uses the network (`check` never does). Reads a
    /// token from GITHUB_TOKEN or GH_TOKEN when one is set, and needs `curl`.
    /// A failed fetch writes nothing and exits 2. Run it when `check` reports
    /// a citation the snapshot predates, then commit the file.
    Refresh,
}

#[derive(Subcommand)]
enum MigrateTarget {
    /// Backfill stable IDs (ADR-0003/0021) into every record lacking one.
    /// Retains the filename's current number as the display number
    /// unchanged -- cross-references keep resolving by filename exactly as
    /// they do today. Dry-run by default.
    Ids {
        /// Write the stable IDs. Without it nothing is written.
        #[arg(long)]
        apply: bool,
    },

    /// Rename every record file whose name does not match its type's declared
    /// filename convention (`identity.pattern`, else `TYPE-NNNN-slug.md`) and
    /// rewrite the citations of the renamed paths. The number and slug are kept,
    /// so a record's `Stable-Id` and id do not change. Reports every rename, every
    /// rewritten citation, and every citation in a file it does not edit. Dry-run
    /// by default.
    Filenames {
        /// Rename the files and rewrite the citations. Without it nothing is written.
        #[arg(long)]
        apply: bool,
    },

    /// Rewrite the config from the previous schema version to the current one,
    /// in place, keeping its comments. Reports every key it added, changed,
    /// renamed, moved or dropped, and reports nothing to do when the config is
    /// already current. A version outside what this build reads is refused. A
    /// config under a path gate of its own `authority` table is rewritten only
    /// for a person in the gate's group.
    Config {
        /// Who runs this: a config under a path gate is rewritten only with `human`
        /// and a login `gh` verifies that is in the gate's group.
        #[arg(long)]
        actor: Option<ActorArg>,
    },

    /// Field-rollout assistant for a newly-required field. Only --report
    /// exists so far: a read-only preview of which existing records would
    /// newly fail, before the field is ever added to config.
    /// --assist-waivers and --apply are not implemented yet.
    Schema {
        /// Preview which records lack a real value for --field, without
        /// requiring it in config first.
        #[arg(long, required = true)]
        report: bool,
        /// The field to preview, as a record header names it.
        #[arg(long, required = true)]
        field: Option<String>,
    },
}

/// The values `fix --actor` accepts; `unspecified` is what a run without the
/// flag records, not a value to pass.
#[derive(Clone, Copy, clap::ValueEnum)]
pub(crate) enum ActorArg {
    Agent,
    Human,
}

impl From<ActorArg> for urzua_core::fix::ActorKind {
    fn from(actor: ActorArg) -> Self {
        match actor {
            ActorArg::Agent => urzua_core::fix::ActorKind::Agent,
            ActorArg::Human => urzua_core::fix::ActorKind::Human,
        }
    }
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum RoadmapFormat {
    /// The roadmap as JSON (the default).
    Json,
    /// One self-contained HTML page.
    Html,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum ExportFormat {
    /// Not implemented: exits 2.
    Agdr,
    /// Every record as plain JSON data (SPEC-1).
    Json,
}

/// Turns a panic into the JSON `not-run` envelope and exit 2.
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        use std::io::Write;
        let out = serde_json::json!({ "status": "not-run", "error": info.to_string().split_whitespace().collect::<Vec<_>>().join(" "), "error_kinds": ["internal"], "schema_version": REPORT_SCHEMA_VERSION, "next_action": null, "next_action_argv": null, "next_action_reason": null, "next_action_inputs": [] });
        // write_all + let-ignore, never println!/a panicking macro here -- a
        // broken pipe during the hook itself would double-panic and abort
        // with no output at all, defeating the hook's entire purpose.
        let _ = std::io::stdout().write_all(escape_line_ends(&out.to_string()).as_bytes());
        let _ = std::io::stdout().write_all(b"\n");
        // The documented code for "could not run" is 2; Rust's default for an
        // unwinding panic out of main is 101 (MILE-176).
        std::process::exit(2);
    }));
}

/// `--help`/`--version` surface as `Err(_)` too (`ErrorKind::DisplayHelp`/
/// `DisplayVersion`), not a separate success path -- print as clap already
/// rendered them and exit 0, the one stated plain-text exception (matching
/// `cargo`'s own convention: help/version are never gated behind a
/// machine-format flag). Every other parse error goes through the same
/// `emit()`/`CouldNotRun` path as any other fatal command error.
fn main() -> ExitCode {
    install_panic_hook();

    // Records that a `hooks verify --run` reached this process, and changes
    // nothing else: the run goes on exactly as it would have.
    commands::hooks_verify::record_probe();

    panic_if_requested();

    match parse_cli() {
        Ok(cli) => dispatch(cli.config, cli.command),
        Err(code) => code,
    }
}

/// Runs the parsed command. Kept apart from `main` so neither is near SPEC-22's
/// 100-line bound.
fn dispatch(config: Option<PathBuf>, command: Command) -> ExitCode {
    match command {
        Command::Check {
            base,
            fail_on,
            form,
            stdin_path,
            at,
            rules,
            actors,
            actors_expected,
            paths,
        } => commands::check::run(
            config,
            commands::check::CheckArgs {
                paths,
                base,
                fail_on: fail_on.map(Into::into),
                form: form.map(Into::into),
                stdin_path,
                at,
                rules,
                actors,
                actors_expected,
                ..Default::default()
            },
        ),
        Command::Explain {
            types: true, full, ..
        } => commands::explain_types::run(
            config,
            if full {
                commands::explain_types::Mode::Full
            } else {
                commands::explain_types::Mode::Summary
            },
        ),
        Command::Explain {
            record_type: Some(t),
            ..
        } => commands::explain_types::run(config, commands::explain_types::Mode::One(t)),
        Command::Explain { path, rule, .. } => commands::explain::run(config, path, rule),
        Command::Graph => commands::graph::run(config),
        roadmap @ Command::Roadmap { .. } => dispatch_roadmap(config, roadmap),
        board @ Command::Board { .. } => dispatch_board(config, board),
        Command::Mcp { root } => commands::mcp::run(config, root),
        Command::New {
            record_type,
            title,
            by,
            folder,
            name,
        } => commands::new::run(config, record_type, title, by, folder, name),
        Command::Waive(args) => commands::waive::run(config, args),
        Command::Migrate { target } => dispatch_migrate(config, target),
        export @ Command::Export { .. } => dispatch_export(config, export),
        Command::Import { .. } => not_implemented("import"),
        init @ Command::Init { .. } => dispatch_init(config, init),
        Command::Harness { target } => dispatch_harness(config, target),
        Command::Judge => harness::run_judge(config),
        Command::Hooks { target } => dispatch_hooks(config, target),
        Command::Describe => commands::describe::run(<Cli as clap::CommandFactory>::command()),
        Command::Doctor => commands::doctor::run(config),
        Command::Rules => commands::rules::run(),
        Command::Index { apply } => commands::index::run(config, apply),
        Command::Refs {
            target: RefsTarget::Refresh,
        } => commands::refs::run_refresh(config),
        Command::Reverify {
            ids,
            apply,
            pin_only,
            by,
            actor,
            force,
            reason,
        } => commands::reverify::run(
            config,
            commands::reverify::ReverifyArgs {
                ids,
                apply,
                pin_only,
                by,
                actor: actor.map_or(urzua_core::fix::ActorKind::Unspecified, Into::into),
                force,
                reason,
            },
        ),
        fix @ Command::Fix { .. } => dispatch_fix(config, fix),
        Command::Supersede(args) => commands::supersede::run(config, args),
    }
}

/// Debug builds only: lets the acceptance test prove the panic exit code.
#[cfg(debug_assertions)]
fn panic_if_requested() {
    if std::env::var_os("URZUA_TEST_PANIC").is_some() {
        panic!("URZUA_TEST_PANIC set");
    }
}

#[cfg(not(debug_assertions))]
fn panic_if_requested() {}

fn dispatch_export(config: Option<PathBuf>, export: Command) -> ExitCode {
    let Command::Export {
        format,
        no_raw_text,
        no_text,
        no_checklist_items,
    } = export
    else {
        unreachable!("dispatch_export is called only for the Export command")
    };
    match format {
        ExportFormat::Json => commands::export::run(
            config,
            &commands::export::ExportOptions {
                raw_text: !(no_raw_text || no_text),
                section_text: !no_text,
                checklist_items: !no_checklist_items,
            },
        ),
        ExportFormat::Agdr => not_implemented("export"),
    }
}

fn dispatch_roadmap(config: Option<PathBuf>, roadmap: Command) -> ExitCode {
    let Command::Roadmap {
        repos,
        at,
        format,
        out,
        serve,
        port,
        allowed_hosts,
    } = roadmap
    else {
        unreachable!("dispatch_roadmap is called only for the Roadmap command")
    };
    commands::roadmap::run(
        config,
        commands::roadmap::RoadmapArgs {
            repos,
            at,
            html: matches!(format, Some(RoadmapFormat::Html)),
            out,
            serve,
            port,
            allowed_hosts,
        },
    )
}

fn dispatch_board(config: Option<PathBuf>, board: Command) -> ExitCode {
    let Command::Board {
        at,
        out,
        prompt,
        serve,
        port,
        allowed_hosts,
    } = board
    else {
        unreachable!("dispatch_board is called only for the Board command")
    };
    commands::board::run(
        config,
        commands::board::BoardArgs {
            at,
            out,
            serve,
            port,
            allowed_hosts,
            prompt,
        },
    )
}

fn dispatch_fix(config: Option<PathBuf>, fix: Command) -> ExitCode {
    let Command::Fix {
        paths,
        stdin_path,
        tier,
        apply,
        ids,
        by,
        actor,
        force,
        rebaseline,
        conflicts,
        reason,
        pin,
        replace,
        remove,
        base,
        from_commit,
    } = fix
    else {
        unreachable!("dispatch_fix is called only for the Fix command")
    };
    commands::fix::run(
        config,
        commands::fix::FixArgs {
            paths,
            stdin_path,
            tier,
            apply,
            ids,
            by,
            actor: actor.map_or(urzua_core::fix::ActorKind::Unspecified, Into::into),
            force,
            rebaseline,
            conflicts,
            reason,
            pin,
            replace,
            remove,
            base,
            from_commit,
        },
    )
}

fn dispatch_init(config: Option<PathBuf>, init: Command) -> ExitCode {
    let Command::Init {
        dry_run,
        types,
        dir,
    } = init
    else {
        unreachable!("dispatch_init is called only for the Init command")
    };
    commands::init::run(
        config,
        commands::init::InitArgs {
            dry_run,
            types,
            dir,
        },
    )
}

fn dispatch_migrate(config: Option<PathBuf>, target: MigrateTarget) -> ExitCode {
    match target {
        MigrateTarget::Ids { apply } => commands::migrate::run_ids(config, apply),
        MigrateTarget::Filenames { apply } => commands::migrate_filenames::run(config, apply),
        MigrateTarget::Config { actor } => {
            commands::migrate::run_config(config, actor.map(Into::into))
        }
        MigrateTarget::Schema {
            report: true,
            field: Some(field),
        } => commands::migrate::run_schema_report(config, field),
        MigrateTarget::Schema { .. } => emit(&CouldNotRun::new(
            FailureKind::Usage,
            "pass --report --field <Name> (--assist-waivers and --apply are not implemented yet)",
        )),
    }
}

fn dispatch_hooks(config: Option<PathBuf>, target: HooksTarget) -> ExitCode {
    match target {
        HooksTarget::Install {
            dry_run,
            write_config,
            actor,
        } => commands::hooks::run_install(config, dry_run, write_config, actor.map(Into::into)),
        HooksTarget::Status => commands::hooks::run_status(config),
        HooksTarget::Uninstall { dry_run, actor } => {
            commands::hooks::run_uninstall(config, dry_run, actor.map(Into::into))
        }
        HooksTarget::Run { hook } => commands::hooks::run_hook(config, hook),
        HooksTarget::Verify {
            hook,
            run,
            allow_outside,
        } => commands::hooks_verify::run_verify(config, hook, run, allow_outside),
    }
}

fn dispatch_harness(config: Option<PathBuf>, target: HarnessTarget) -> ExitCode {
    match target {
        HarnessTarget::Install {
            adapter,
            dry_run,
            actor,
        } => harness::run_install(config, adapter, dry_run, actor.map(Into::into)),
        HarnessTarget::Status => harness::run_status(config),
        HarnessTarget::Update {
            force,
            dry_run,
            actor,
        } => harness::run_update(config, force, dry_run, actor.map(Into::into)),
        HarnessTarget::Uninstall { dry_run, actor } => {
            harness::run_uninstall(config, dry_run, actor.map(Into::into))
        }
        HarnessTarget::Adapters => harness::run_adapters(),
        HarnessTarget::Limits => harness::run_limits(config),
        HarnessTarget::Hook { adapter, event } => harness::run_hook(&adapter, &event),
        HarnessTarget::Record { step, args } => harness::run_record(&step, &args),
        HarnessTarget::Run {
            event: HarnessRun::Edit,
        } => harness::run_edit(config),
        HarnessTarget::Run {
            event: HarnessRun::SessionStart,
        } => harness::run_session_start(config),
        HarnessTarget::Run {
            event: HarnessRun::PostCommand,
        } => harness::run_post_command(config),
        HarnessTarget::Run {
            event: HarnessRun::Question,
        } => harness::run_question(config),
        HarnessTarget::Run {
            event: HarnessRun::Answer,
        } => harness::run_answer(config),
    }
}

/// Exit code 2: could not run at all -- distinct from "ran and found
/// nothing," per SPEC-0001's exit-code contract.
fn not_implemented(name: &str) -> ExitCode {
    emit(&CouldNotRun::new(
        FailureKind::Usage,
        format!("`urzua {name}` is not implemented yet -- see docs/specs/SPEC-1-cli.md"),
    ))
}

/// Applies `--as-of` before any command reads a date. A date is refused (exit
/// 2) when it is malformed, when the command compares no dates, or when the
/// command writes: a revision row or an anchor dated other than the real day
/// would falsify the history it records.
fn fix_evaluation_date(cli: &Cli) -> Result<(), String> {
    let Some(value) = cli.as_of.as_deref() else {
        return Ok(());
    };
    // clap checks `--apply` against `--as-of` only when `--as-of` follows the
    // subcommand: a global given before it is propagated after validation.
    let (name, writes) = match &cli.command {
        Command::Check { .. } => ("check", false),
        Command::Fix { apply, .. } => ("fix", *apply),
        Command::Reverify { apply, .. } => ("reverify", *apply),
        Command::Waive(args) => ("waive", args.apply),
        other => {
            return Err(format!(
                "--as-of is not accepted by `urzua {}`: it compares no dates against an evaluation date (it applies to check, fix, reverify and waive)",
                command_name(other)
            ))
        }
    };
    if writes {
        return Err(format!(
            "--as-of cannot be combined with --apply on `urzua {name}`: the revision row and anchor it writes carry the real date, and a different one would falsify the history. Preview with --as-of and no --apply, then apply without it"
        ));
    }
    urzua_io::set_as_of(value)
}

fn command_name(command: &Command) -> &'static str {
    match command {
        Command::New { .. } => "new",
        Command::Waive(_) => "waive",
        Command::Check { .. } => "check",
        Command::Explain { .. } => "explain",
        Command::Graph => "graph",
        Command::Roadmap { .. } => "roadmap",
        Command::Board { .. } => "board",
        Command::Mcp { .. } => "mcp",
        Command::Migrate { .. } => "migrate",
        Command::Export { .. } => "export",
        Command::Import { .. } => "import",
        Command::Init { .. } => "init",
        Command::Harness { .. } => "harness",
        Command::Judge => "judge",
        Command::Hooks { .. } => "hooks",
        Command::Describe => "describe",
        Command::Doctor => "doctor",
        Command::Rules => "rules",
        Command::Index { .. } => "index",
        Command::Refs { .. } => "refs",
        Command::Fix { .. } => "fix",
        Command::Reverify { .. } => "reverify",
        Command::Supersede(_) => "supersede",
    }
}

/// Parses the command line and fixes the evaluation date; the error is the
/// exit a refused invocation has already printed.
fn parse_cli() -> Result<Cli, ExitCode> {
    // `urzua mcp` serves JSON-RPC frames on stdout, so a refused invocation of it
    // is one JSON object on stderr and nothing on stdout (`SPEC-26`).
    let serving = names_mcp(std::env::args().skip(1));
    let refuse = |message: String| {
        if serving {
            commands::mcp::could_not_start(FailureKind::Usage, &message)
        } else {
            emit(&CouldNotRun::new(FailureKind::Usage, message))
        }
    };
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) => {
            e.exit()
        }
        Err(e) => return Err(refuse(usage_message(&e))),
    };
    fix_evaluation_date(&cli).map_err(refuse)?;
    Ok(cli)
}

/// One sentence naming the argument the parser refused, built from the error's
/// kind and context: the parser's own text carries a `Usage:` block and tips,
/// and `describe` is where the inputs are listed.
fn usage_message(e: &clap::Error) -> String {
    use clap::error::ContextKind;
    let ctx = |kind: ContextKind| e.get(kind).map(ToString::to_string);
    let arg = ctx(ContextKind::InvalidArg);
    let value = ctx(ContextKind::InvalidValue);
    let named = |what: &str| match &arg {
        Some(a) => format!("{what} '{a}'"),
        None => what.to_string(),
    };
    match e.kind() {
        ErrorKind::UnknownArgument => format!("unexpected argument {}", quoted(arg)),
        ErrorKind::InvalidSubcommand => {
            let name = ctx(ContextKind::InvalidSubcommand);
            let hint = if name.as_deref() == Some("audit") {
                "; `audit` was removed, run `urzua check`"
            } else {
                ""
            };
            format!("unrecognized subcommand {}{hint}", quoted(name))
        }
        ErrorKind::InvalidValue | ErrorKind::ValueValidation
            if value.as_deref().is_none_or(str::is_empty) =>
        {
            format!("{} needs a value", named("argument"))
        }
        ErrorKind::ValueValidation
            if value
                .as_deref()
                .is_some_and(urzua_core::placeholders::is_printed) =>
        {
            format!(
                "{} is still the placeholder {} that urzua prints: put your own words there",
                named("argument"),
                quoted(value)
            )
        }
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => {
            let expected = ctx(ContextKind::ValidValue)
                .filter(|v| !v.is_empty())
                .map(|v| format!(" (expected one of: {v})"))
                .unwrap_or_default();
            format!(
                "invalid value {} for {}{expected}",
                quoted(value),
                quoted(arg)
            )
        }
        ErrorKind::MissingRequiredArgument => {
            format!("missing required argument {}", arg.unwrap_or_default())
        }
        ErrorKind::MissingSubcommand | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            "a subcommand is required".to_string()
        }
        ErrorKind::ArgumentConflict => match ctx(ContextKind::PriorArg) {
            Some(prior) => format!("{} cannot be used with '{prior}'", named("argument")),
            None => format!("{} conflicts with another argument", named("argument")),
        },
        ErrorKind::NoEquals => format!("{} needs a value after '='", named("argument")),
        ErrorKind::WrongNumberOfValues | ErrorKind::TooFewValues | ErrorKind::TooManyValues => {
            format!("wrong number of values for {}", quoted(arg))
        }
        ErrorKind::InvalidUtf8 => "an argument is not valid UTF-8".to_string(),
        _ => {
            let text = e.to_string();
            let first = text
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("the arguments are not valid");
            first.strip_prefix("error: ").unwrap_or(first).to_string()
        }
    }
}

fn quoted(value: Option<String>) -> String {
    value.map_or_else(|| "(unnamed)".to_string(), |v| format!("'{v}'"))
}

/// A free-text argument, refused while it is still a placeholder `urzua`
/// prints: recorded as given it would say nothing (`BUG-308`).
fn filled(text: &str) -> Result<String, String> {
    if urzua_core::placeholders::is_printed(text) {
        return Err("a placeholder urzua prints".to_string());
    }
    Ok(text.to_string())
}

/// Whether the first word of the command line that is not a flag (or a flag's
/// value) is `mcp`: the subcommand, read before clap has accepted the line, so
/// a line clap refuses can still be answered the way `mcp` answers.
fn names_mcp(args: impl Iterator<Item = String>) -> bool {
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" | "--as-of" => {
                args.next();
            }
            "--" => return false,
            flag if flag.starts_with('-') => {}
            word => return word == "mcp",
        }
    }
    false
}

#[cfg(test)]
mod could_not_serialise_tests {
    use super::*;

    #[test]
    fn the_serialise_failure_envelope_carries_the_next_action_keys() {
        let err = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let v: serde_json::Value = serde_json::from_str(&could_not_serialise(&err)).unwrap();
        for key in [
            "next_action",
            "next_action_argv",
            "next_action_reason",
            "next_action_inputs",
        ] {
            assert!(v.get(key).is_some(), "missing {key}: {v}");
        }
        assert_eq!(v["status"], "not-run", "{v}");
    }
}
