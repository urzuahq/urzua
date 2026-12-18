//! The `harness` configuration key (`ADR-89` section 3, `MILE-198`): which
//! adapters a repository installs, the file its agent-instructions block lives
//! in, and which guardrails are on and what each does when it cannot judge.
//!
//! The engine names no agent vendor here or anywhere else: an adapter and a
//! guardrail are names the repository declares, checked against what the
//! build ships (`GUARDRAILS`) and, at install, against what the chosen adapter
//! provides. A key or guardrail this build does not know is not dropped: it is
//! kept in `problems`, which `urzua harness install` and `urzua doctor` report.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod limits;
pub use limits::Limits;

/// What a guardrail does when it cannot judge (`ADR-89` section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OnUnjudged {
    /// Let the edit through with a loud message (`ADR-71`).
    Allow,
    /// Refuse an agent's edit. A person edits outside the agent harness.
    Deny,
}

impl OnUnjudged {
    pub fn as_str(self) -> &'static str {
        match self {
            OnUnjudged::Allow => "allow",
            OnUnjudged::Deny => "deny",
        }
    }
}

/// What an edit-tool write outside the session's repository does (`ADR-89`
/// amendment of 2026-11-09, `harness.outside_writes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutsideWrites {
    /// The repository that holds the file judges it, and a place with no gates
    /// judges nothing (the behaviour before the key existed).
    #[default]
    Allow,
    /// A file of a linked worktree of the session's repository is also judged
    /// against the session's own configuration; deny wins.
    Shared,
    /// An agent's write outside the session's repository is refused while any
    /// guardrail is enabled, except under `allow_paths`.
    Deny,
}

impl OutsideWrites {
    pub fn as_str(self) -> &'static str {
        match self {
            OutsideWrites::Allow => "allow",
            OutsideWrites::Shared => "shared",
            OutsideWrites::Deny => "deny",
        }
    }
}

/// One guardrail this build knows: its name, whether it takes `on_unjudged`,
/// and what that defaults to. `acceptance` defaults to `deny` because an
/// unjudged status gate is not a gate; `protected-paths` defaults to `allow`
/// with a report, since CI's gate fails closed (`ADR-114` item 2), and a
/// repository opts in to `deny`.
pub struct GuardrailInfo {
    pub name: &'static str,
    pub takes_on_unjudged: bool,
    pub default_on_unjudged: OnUnjudged,
}

/// Every guardrail name `harness.guardrails` accepts.
pub const GUARDRAILS: &[GuardrailInfo] = &[
    GuardrailInfo {
        name: "editor-hook",
        takes_on_unjudged: true,
        default_on_unjudged: OnUnjudged::Allow,
    },
    GuardrailInfo {
        name: "post-command",
        takes_on_unjudged: false,
        default_on_unjudged: OnUnjudged::Allow,
    },
    GuardrailInfo {
        name: "session-start",
        takes_on_unjudged: false,
        default_on_unjudged: OnUnjudged::Allow,
    },
    GuardrailInfo {
        name: "acceptance",
        takes_on_unjudged: true,
        default_on_unjudged: OnUnjudged::Deny,
    },
    GuardrailInfo {
        name: "protected-paths",
        takes_on_unjudged: true,
        default_on_unjudged: OnUnjudged::Allow,
    },
];

/// The guardrails that need the top-level `authority` table to enforce
/// anything: enabling one without it is a load error (`ADR-89` section 3).
pub const NEEDS_AUTHORITY: &[&str] = &["acceptance", "protected-paths"];

pub fn guardrail_info(name: &str) -> Option<&'static GuardrailInfo> {
    GUARDRAILS.iter().find(|g| g.name == name)
}

/// The load error for a `harness.guardrails` name this build does not ship,
/// suggesting the nearest valid name when one is close.
fn unknown_guardrail_message(name: &str) -> String {
    let hint = nearest_name(name, GUARDRAILS.iter().map(|g| g.name))
        .map(|valid| format!("; did you mean '{valid}'?"))
        .unwrap_or_default();
    format!(
        "harness.guardrails names '{name}', which this build does not know{hint} (it ships: {})",
        GUARDRAILS
            .iter()
            .map(|g| g.name)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// The candidate closest to `name` by edit distance, when one is close enough
/// to be a likely misspelling: within a third of the name's length, and at
/// least two edits. Ties go to the alphabetically first candidate.
pub fn nearest_name<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    candidates
        .map(|c| (edit_distance(name, c), c))
        .min()
        .filter(|(distance, _)| *distance <= (name.chars().count() / 3).max(2))
        .map(|(_, c)| c)
}

/// Levenshtein distance between two short names.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (row[j + 1] + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != *cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

/// What the editor hook does with an edit whose only new errors are the
/// missing other half of a declared relation pair (`MILE-287`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PendingPair {
    /// Refuse it, naming the `urzua fix` command that writes the other half.
    Refuse,
    /// Allow it and name the other half that is now required. The default by
    /// the maintainer's decision of 2026-11-16, an exception to `ADR-101`'s
    /// "a code default equals the behaviour before the key".
    #[default]
    Allow,
}

/// How much the editor hook says about an edit it judged (`editor-hook.output`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputLevel {
    Silent,
    #[default]
    Short,
    Verbose,
}

/// The `editor-hook.output` mapping as declared: a level and any part set on
/// its own, which wins over the level.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutputDecl {
    pub level: Option<OutputLevel>,
    pub pass_line: Option<bool>,
    pub rules_ran: Option<bool>,
    pub skipped_rules: Option<bool>,
    pub warnings: Option<bool>,
    pub info: Option<bool>,
    pub blocking_detail: Option<bool>,
    pub system_message: Option<bool>,
}

/// What the editor hook prints about a judged edit, each part resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputParts {
    /// The one line saying the edit was judged and passed.
    pub pass_line: bool,
    /// The count of rules that ran, in the pass line.
    pub rules_ran: bool,
    /// The enabled rules a single-record edit cannot judge, by name.
    pub skipped_rules: bool,
    /// Warnings and errors already on disk, one line each.
    pub warnings: bool,
    /// Info findings, one line each; when off they are counted in the pass line.
    pub info: bool,
    /// The full explanation under a block; the findings are always listed.
    pub blocking_detail: bool,
    /// Whether the person is shown the message too, not only the agent.
    pub system_message: bool,
}

const OUTPUT_KEYS: &[&str] = &[
    "level",
    "pass_line",
    "rules_ran",
    "skipped_rules",
    "warnings",
    "info",
    "blocking_detail",
    "system_message",
];

impl OutputDecl {
    pub fn parts(&self) -> OutputParts {
        let level = self.level.unwrap_or_default();
        let (on, verbose) = (level != OutputLevel::Silent, level == OutputLevel::Verbose);
        OutputParts {
            pass_line: self.pass_line.unwrap_or(on),
            rules_ran: self.rules_ran.unwrap_or(on),
            skipped_rules: self.skipped_rules.unwrap_or(verbose),
            warnings: self.warnings.unwrap_or(on),
            info: self.info.unwrap_or(verbose),
            blocking_detail: self.blocking_detail.unwrap_or(verbose),
            system_message: self.system_message.unwrap_or(verbose),
        }
    }
}

/// `editor-hook.output`: a mapping of `level` (silent, short or verbose) and
/// the parts, each true or false.
fn read_output(val: &yaml_serde::Value) -> Result<OutputDecl, String> {
    let mut out = OutputDecl::default();
    out.level = read_level_parts(
        val,
        "harness.guardrails.editor-hook.output",
        OUTPUT_KEYS,
        |key, on| {
            let slot = match key {
                "pass_line" => &mut out.pass_line,
                "rules_ran" => &mut out.rules_ran,
                "skipped_rules" => &mut out.skipped_rules,
                "warnings" => &mut out.warnings,
                "info" => &mut out.info,
                "blocking_detail" => &mut out.blocking_detail,
                _ => &mut out.system_message,
            };
            *slot = Some(on);
        },
    )?;
    Ok(out)
}

/// An `output` mapping: `level` (silent, short or verbose) and boolean parts
/// named in `keys`, each handed to `set`. Returns the level, if declared.
fn read_level_parts(
    val: &yaml_serde::Value,
    at: &str,
    keys: &[&str],
    mut set: impl FnMut(&str, bool),
) -> Result<Option<OutputLevel>, String> {
    let map = val
        .as_mapping()
        .ok_or_else(|| format!("{at} must be a mapping of level and parts"))?;
    let mut level = None;
    for (k, v) in map {
        let written;
        let key = match k.as_str() {
            Some(s) => s,
            None => {
                written = yaml_serde::to_string(k).unwrap_or_default();
                written.trim()
            }
        };
        if key == "level" {
            level = Some(match v.as_str() {
                Some("silent") => OutputLevel::Silent,
                Some("short") => OutputLevel::Short,
                Some("verbose") => OutputLevel::Verbose,
                _ => return Err(format!("{at}.level must be silent, short or verbose")),
            });
            continue;
        }
        if !keys.contains(&key) {
            return Err(format!(
                "{at} has the key '{key}', which it does not take (it reads {})",
                keys.join(", ")
            ));
        }
        set(
            key,
            v.as_bool()
                .ok_or_else(|| format!("{at}.{key} must be true or false"))?,
        );
    }
    Ok(level)
}

/// How the session-start check reports an installed bundle newer than the
/// running binary (`session-start.output.version`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VersionNotice {
    /// Not reported.
    Off,
    /// Told to the agent alone: not counted, not shown to the person.
    Info,
    /// A readiness problem, counted and shown.
    #[default]
    Warning,
}

impl VersionNotice {
    pub fn as_str(self) -> &'static str {
        match self {
            VersionNotice::Off => "off",
            VersionNotice::Info => "info",
            VersionNotice::Warning => "warning",
        }
    }
}

/// A character `update_command` may not hold: it is printed inside a code span
/// on one line of the agent's context.
fn forbidden_in_command(c: char) -> bool {
    c.is_control() || c == '`' || c == '\u{2028}' || c == '\u{2029}'
}

fn read_session_output(val: &yaml_serde::Value) -> Result<Option<VersionNotice>, String> {
    const AT: &str = "harness.guardrails.session-start.output";
    let map = val
        .as_mapping()
        .ok_or_else(|| format!("{AT} must be a mapping (version: off, info or warning)"))?;
    let mut level = None;
    for (k, v) in map {
        match k.as_str() {
            Some("version") => {
                level = Some(match v.as_str() {
                    Some("off") => VersionNotice::Off,
                    Some("info") => VersionNotice::Info,
                    Some("warning") => VersionNotice::Warning,
                    _ => return Err(format!("{AT}.version must be off, info or warning")),
                })
            }
            _ => {
                return Err(format!(
                    "{AT} has a key it does not take (it reads version)"
                ))
            }
        }
    }
    Ok(level)
}

/// The `post-command.output` mapping as declared: a level and any part set on
/// its own, which wins over the level.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostOutputDecl {
    pub level: Option<OutputLevel>,
    pub findings: Option<bool>,
    pub detail: Option<bool>,
    pub repeat: Option<bool>,
}

/// What the post-command check tells the agent and the person, each part
/// resolved. A gated move, a protected-path change and the first report of a
/// cause that could not be judged are told at every level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostOutputParts {
    /// The findings in records the command changed, one line each, for the agent.
    pub findings: bool,
    /// The full explanation in place of one short line.
    pub detail: bool,
    /// A cause that could not be judged, or a scan limit, said on every
    /// command rather than once per session.
    pub repeat: bool,
}

const POST_OUTPUT_KEYS: &[&str] = &["level", "findings", "detail", "repeat"];

impl PostOutputDecl {
    pub fn parts(&self) -> PostOutputParts {
        let level = self.level.unwrap_or_default();
        PostOutputParts {
            findings: self.findings.unwrap_or(level != OutputLevel::Silent),
            detail: self.detail.unwrap_or(level == OutputLevel::Verbose),
            repeat: self.repeat.unwrap_or(false),
        }
    }
}

fn read_post_output(val: &yaml_serde::Value) -> Result<PostOutputDecl, String> {
    let mut out = PostOutputDecl::default();
    out.level = read_level_parts(
        val,
        "harness.guardrails.post-command.output",
        POST_OUTPUT_KEYS,
        |key, on| {
            let slot = match key {
                "findings" => &mut out.findings,
                "detail" => &mut out.detail,
                _ => &mut out.repeat,
            };
            *slot = Some(on);
        },
    )?;
    Ok(out)
}

/// How the `acceptance` guardrail meets an agent's gated move: refuse it, or
/// ask the person at the keyboard through the agent host (`ADR-102`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InSession {
    #[default]
    Refuse,
    Ask,
}

impl InSession {
    pub fn as_str(self) -> &'static str {
        match self {
            InSession::Refuse => "refuse",
            InSession::Ask => "ask",
        }
    }
}

impl PendingPair {
    pub fn as_str(self) -> &'static str {
        match self {
            PendingPair::Refuse => "refuse",
            PendingPair::Allow => "allow",
        }
    }
}

/// One guardrail as the repository declared it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guardrail {
    pub enabled: bool,
    /// `None` is the guardrail's default (`GuardrailInfo::default_on_unjudged`).
    pub on_unjudged: Option<OnUnjudged>,
    /// `editor-hook` only; `None` is `allow`.
    pub pending_pair: Option<PendingPair>,
    /// `editor-hook` only; `None` is the `short` level.
    pub output: Option<OutputDecl>,
    /// `post-command` only; `None` is the `short` level.
    pub post_output: Option<PostOutputDecl>,
    /// `session-start` only, `output.version`; `None` is `warning`.
    pub version_notice: Option<VersionNotice>,
    /// `post-command` only: the ref whose tree a gated change is compared
    /// with; `None` is [`DEFAULT_BASE`].
    pub base: Option<String>,
    /// `post-command` only: the level of a gated change whose content is the
    /// one on `base`; `None` is `info`.
    pub base_match: Option<crate::report::FindingSeverity>,
    /// `acceptance` only; `None` is `refuse`.
    pub in_session: Option<InSession>,
    /// `protected-paths` only: the protected-path entries an agent's edit is
    /// refused at; an edit to any other protected path is allowed and reported
    /// after it (`ADR-114` item 3). `None` refuses every protected path.
    pub refuse_at_edit: Option<Vec<String>>,
    /// `protected-paths` only: the command asked about an edit the guardrail
    /// would refuse (`MILE-439`); `None` refuses without asking.
    pub judge: Option<JudgeDecl>,
}

/// What a protected-path refusal does when the judge cannot answer (it exits
/// nonzero, times out, or writes no verdict). There is no `allow`: a judge that
/// cannot answer never lets a protected edit through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JudgeOnError {
    Escalate,
    Refuse,
}

/// `harness.guardrails.protected-paths.judge` (`MILE-439`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgeDecl {
    /// The argv run with no shell, in the repository root.
    pub command: Vec<String>,
    pub timeout_s: u64,
    pub on_error: JudgeOnError,
}

/// `judge.timeout_s` when it is not declared.
pub const JUDGE_DEFAULT_TIMEOUT_S: u64 = 10;

/// The post-command comparison ref when `base` is not declared: the remote's
/// default branch as a clone records it.
pub const DEFAULT_BASE: &str = "origin/HEAD";

/// The `harness` key. An absent key is `None` in `Config`: it installs and
/// enables nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HarnessDecl {
    /// The adapters `urzua harness install` writes when `--adapter` is not
    /// given.
    pub adapters: Vec<String>,
    /// The repository's agent-instructions file, which carries the marked
    /// block (`ADR-89` section 1). The engine assumes no name.
    pub instructions_file: Option<String>,
    pub guardrails: BTreeMap<String, Guardrail>,
    /// `outside_writes`, when declared; `None` is undeclared, which acts as
    /// `allow` and which `urzua doctor` warns about while a guardrail is on.
    pub outside_writes: Option<OutsideWrites>,
    /// Absolute or `~`-relative directories an agent may write under with
    /// `outside_writes: deny`.
    pub allow_paths: Vec<String>,
    /// `report_outside_writes`: whether the editor hook says so when it allows a
    /// write outside the session's repository without judging it. Off by default
    /// (decided by the maintainer on 2026-11-16, MILE-278).
    pub report_outside_writes: bool,
    /// `update_command`: what the repository tells an agent to run when its
    /// binary is older than the installed bundle.
    pub update_command: Option<String>,
    /// `limits`: only the declared keys; the rest are built-in.
    pub limits: Limits,
    /// Keys and guardrails this build does not know, and values a guardrail
    /// does not take. Reported at install and by `doctor`, never skipped.
    pub problems: Vec<String>,
    /// The unknown keys among `problems`, structured: where the key sits, what
    /// it is, and the nearest key the build does read. `urzua check` reports
    /// each as a warning notice (`ADR-89` amendment of 2026-11-07).
    pub unknown_keys: Vec<UnknownKey>,
}

/// A key the build does not read, found inside `harness` or a known guardrail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownKey {
    /// Where it sits: `harness` or `harness.guardrails.<name>`.
    pub subject: String,
    pub key: String,
    /// The valid key it is closest to, when one is close enough to be a likely
    /// misspelling.
    pub nearest: Option<String>,
    /// The valid keys at that place.
    pub valid: Vec<String>,
}

/// The keys the `harness` mapping reads.
const HARNESS_KEYS: &[&str] = &[
    "adapters",
    "instructions_file",
    "guardrails",
    "outside_writes",
    "allow_paths",
    "report_outside_writes",
    "update_command",
    "limits",
];

impl GuardrailInfo {
    /// The keys a guardrail's mapping reads.
    fn keys(&self) -> &'static [&'static str] {
        if self.name == "editor-hook" {
            &["enabled", "on_unjudged", "pending_pair", "output"]
        } else if self.name == "session-start" {
            &["enabled", "output"]
        } else if self.name == "acceptance" {
            &["enabled", "on_unjudged", "in_session"]
        } else if self.name == "post-command" {
            &["enabled", "base", "base_match", "output"]
        } else if self.name == "protected-paths" {
            &["enabled", "on_unjudged", "refuse_at_edit", "judge"]
        } else if self.takes_on_unjudged {
            &["enabled", "on_unjudged"]
        } else {
            &["enabled"]
        }
    }
}

impl HarnessDecl {
    /// Records a key the build does not read, as the `problems` message and as a
    /// structured [`UnknownKey`] with the nearest of the keys read at that place.
    fn note_unknown_key(&mut self, subject: String, key: &str, valid: &[&str], why: &str) {
        self.problems
            .push(format!("{subject} has the key '{key}', {why}"));
        self.unknown_keys.push(UnknownKey {
            subject,
            key: key.to_string(),
            nearest: nearest_name(key, valid.iter().copied()).map(str::to_string),
            valid: valid.iter().map(|v| v.to_string()).collect(),
        });
    }

    /// One guardrail's mapping: `enabled`, and the keys the guardrail takes.
    fn read_guardrail<'de, D: serde::Deserializer<'de>>(
        &mut self,
        name: &str,
        info: &GuardrailInfo,
        body: &yaml_serde::Mapping,
    ) -> Result<Guardrail, D::Error> {
        use serde::de::Error;
        let mut guardrail = Guardrail {
            enabled: false,
            on_unjudged: None,
            pending_pair: None,
            output: None,
            post_output: None,
            version_notice: None,
            base: None,
            base_match: None,
            in_session: None,
            refuse_at_edit: None,
            judge: None,
        };
        for (k, val) in body {
            match k.as_str().unwrap_or("?") {
                "enabled" => {
                    guardrail.enabled = val.as_bool().ok_or_else(|| {
                        D::Error::custom(format!(
                            "harness.guardrails.{name}.enabled must be true or false"
                        ))
                    })?
                }
                "on_unjudged" if info.takes_on_unjudged => {
                    guardrail.on_unjudged = Some(match val.as_str() {
                        Some("allow") => OnUnjudged::Allow,
                        Some("deny") => OnUnjudged::Deny,
                        _ => {
                            return Err(D::Error::custom(format!(
                                "harness.guardrails.{name}.on_unjudged must be allow or deny"
                            )))
                        }
                    })
                }
                "pending_pair" if name == "editor-hook" => {
                    guardrail.pending_pair = Some(match val.as_str() {
                        Some("refuse") => PendingPair::Refuse,
                        Some("allow") => PendingPair::Allow,
                        _ => return Err(D::Error::custom(
                            "harness.guardrails.editor-hook.pending_pair must be refuse or allow",
                        )),
                    })
                }
                "output" if name == "editor-hook" => {
                    guardrail.output = Some(read_output(val).map_err(D::Error::custom)?)
                }
                "output" if name == "session-start" => {
                    guardrail.version_notice = read_session_output(val).map_err(D::Error::custom)?
                }
                "output" if name == "post-command" => {
                    guardrail.post_output =
                        Some(read_post_output(val).map_err(D::Error::custom)?)
                }
                "in_session" if name == "acceptance" => {
                    read_in_session(&mut guardrail, val)
                        .map_err(D::Error::custom)?
                }
                "refuse_at_edit" if name == "protected-paths" => {
                    guardrail.refuse_at_edit =
                        Some(read_refuse_at_edit(val).map_err(D::Error::custom)?)
                }
                "judge" if name == "protected-paths" => {
                    guardrail.judge = Some(self.read_judge(val).map_err(D::Error::custom)?)
                }
                "base" if name == "post-command" => match val.as_str().map(str::trim) {
                    // A leading '-' would reach git as an option.
                    Some(r) if !r.is_empty() && !r.starts_with('-') => {
                        guardrail.base = Some(r.to_string())
                    }
                    _ => {
                        return Err(D::Error::custom(
                            "harness.guardrails.post-command.base must be a git ref not starting with '-'",
                        ))
                    }
                },
                "base_match" if name == "post-command" => {
                    guardrail.base_match = Some(read_base_match(val).map_err(D::Error::custom)?)
                }
                other => self.note_unknown_key(
                    format!("harness.guardrails.{name}"),
                    other,
                    info.keys(),
                    "which it does not take",
                ),
            }
        }
        Ok(guardrail)
    }

    /// `protected-paths.judge`: `command`, a non-empty list of non-blank
    /// strings; `timeout_s`, a positive whole number; `on_error`, `escalate`
    /// or `refuse`. Another key is reported as unknown.
    fn read_judge(&mut self, val: &yaml_serde::Value) -> Result<JudgeDecl, String> {
        const AT: &str = "harness.guardrails.protected-paths.judge";
        const KEYS: [&str; 3] = ["command", "timeout_s", "on_error"];
        let map = val
            .as_mapping()
            .ok_or_else(|| format!("{AT} must be a mapping with a command"))?;
        let mut judge = JudgeDecl {
            command: Vec::new(),
            timeout_s: JUDGE_DEFAULT_TIMEOUT_S,
            on_error: JudgeOnError::Escalate,
        };
        for (k, v) in map {
            match k.as_str().unwrap_or("?") {
                "command" => {
                    let must = || format!("{AT}.command must be a non-empty list of non-blank strings (the argv, run with no shell)");
                    let list = v.as_sequence().ok_or_else(must)?;
                    judge.command = list
                        .iter()
                        .map(|a| match a.as_str() {
                            Some(s) if !s.trim().is_empty() => Ok(s.to_string()),
                            _ => Err(must()),
                        })
                        .collect::<Result<_, _>>()?;
                }
                "timeout_s" => {
                    judge.timeout_s = v.as_u64().filter(|n| *n > 0).ok_or_else(|| {
                        format!("{AT}.timeout_s must be a positive whole number of seconds")
                    })?
                }
                "on_error" => {
                    judge.on_error = match v.as_str() {
                        Some("escalate") => JudgeOnError::Escalate,
                        Some("refuse") => JudgeOnError::Refuse,
                        _ => return Err(format!("{AT}.on_error must be escalate or refuse (allow is not accepted: a judge that cannot answer never lets a protected edit through)")),
                    }
                }
                other => self.note_unknown_key(AT.to_string(), other, &KEYS, "which it does not take"),
            }
        }
        if judge.command.is_empty() {
            return Err(format!("{AT}.command must be a non-empty list of non-blank strings (the argv, run with no shell)"));
        }
        Ok(judge)
    }

    /// The effective `outside_writes`: the declared value, else `allow`.
    pub fn outside_writes(&self) -> OutsideWrites {
        self.outside_writes.unwrap_or_default()
    }

    /// Whether any guardrail is enabled.
    pub fn any_enabled(&self) -> bool {
        self.guardrails.values().any(|g| g.enabled)
    }

    /// The effective `editor-hook.pending_pair`: the declared value, else `allow`.
    pub fn pending_pair(&self) -> PendingPair {
        self.guardrails
            .get("editor-hook")
            .and_then(|g| g.pending_pair)
            .unwrap_or_default()
    }

    /// The effective `editor-hook.output`: the declared parts over the declared
    /// level, else the `short` level.
    pub fn editor_output(&self) -> OutputParts {
        self.guardrails
            .get("editor-hook")
            .and_then(|g| g.output.clone())
            .unwrap_or_default()
            .parts()
    }

    /// The effective `post-command.output`: the declared parts over the
    /// declared level, else the `short` level.
    pub fn post_output(&self) -> PostOutputParts {
        self.guardrails
            .get("post-command")
            .and_then(|g| g.post_output.clone())
            .unwrap_or_default()
            .parts()
    }

    /// The effective `acceptance.in_session`: the declared value, else `refuse`.
    pub fn in_session(&self) -> InSession {
        self.guardrails
            .get("acceptance")
            .and_then(|g| g.in_session)
            .unwrap_or_default()
    }

    /// The declared `protected-paths.refuse_at_edit`; `None` refuses every
    /// protected path at edit time.
    pub fn refuse_at_edit(&self) -> Option<&[String]> {
        self.guardrails
            .get("protected-paths")
            .and_then(|g| g.refuse_at_edit.as_deref())
    }

    /// The effective `session-start.output.version`.
    /// The declared `protected-paths.judge`, while that guardrail is on.
    pub fn protected_judge(&self) -> Option<&JudgeDecl> {
        self.guardrails
            .get("protected-paths")
            .filter(|g| g.enabled)
            .and_then(|g| g.judge.as_ref())
    }

    pub fn version_notice(&self) -> VersionNotice {
        self.guardrails
            .get("session-start")
            .and_then(|g| g.version_notice)
            .unwrap_or_default()
    }

    /// The effective `post-command.base`.
    pub fn post_command_base(&self) -> &str {
        self.guardrails
            .get("post-command")
            .and_then(|g| g.base.as_deref())
            .unwrap_or(DEFAULT_BASE)
    }

    /// The effective `post-command.base_match`.
    pub fn post_command_base_match(&self) -> crate::report::FindingSeverity {
        self.guardrails
            .get("post-command")
            .and_then(|g| g.base_match)
            .unwrap_or(crate::report::FindingSeverity::Info)
    }

    /// Whether the guardrail is named and on.
    pub fn enabled(&self, name: &str) -> bool {
        self.guardrails.get(name).is_some_and(|g| g.enabled)
    }

    /// The effective `on_unjudged` of a guardrail: the declared value, else its
    /// default. A guardrail that takes none always allows.
    pub fn on_unjudged(&self, name: &str) -> OnUnjudged {
        let Some(info) = guardrail_info(name) else {
            return OnUnjudged::Allow;
        };
        if !info.takes_on_unjudged {
            return OnUnjudged::Allow;
        }
        self.guardrails
            .get(name)
            .and_then(|g| g.on_unjudged)
            .unwrap_or(info.default_on_unjudged)
    }
}

impl<'de> Deserialize<'de> for HarnessDecl {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let value = yaml_serde::Value::deserialize(deserializer)?;
        let Some(map) = value.as_mapping() else {
            return Err(D::Error::custom(
                "harness must be a mapping (adapters, instructions_file, guardrails)",
            ));
        };
        let mut decl = HarnessDecl::default();
        for (key, v) in map {
            let key = key.as_str().unwrap_or("?");
            match key {
                "adapters" => decl.adapters = read_adapters::<D>(v)?,
                "instructions_file" => match v.as_str().map(str::trim) {
                    Some(path) if !path.is_empty() => {
                        decl.instructions_file = Some(path.to_string())
                    }
                    _ => {
                        return Err(D::Error::custom(
                            "harness.instructions_file must be a repository-relative file path",
                        ))
                    }
                },
                "guardrails" => {
                    let guardrails = v.as_mapping().ok_or_else(|| {
                        D::Error::custom("harness.guardrails must be a mapping of guardrail names")
                    })?;
                    for (name, body) in guardrails {
                        let name = name.as_str().unwrap_or("?").to_string();
                        // A misspelled name would otherwise leave the guardrail
                        // it meant off while reading as configured, so it stops
                        // the load for every command (`ADR-89` amendment).
                        let Some(info) = guardrail_info(&name) else {
                            return Err(D::Error::custom(unknown_guardrail_message(&name)));
                        };
                        let body = body.as_mapping().ok_or_else(|| {
                            D::Error::custom(format!(
                                "harness.guardrails.{name} must be a mapping ({{enabled: true}})"
                            ))
                        })?;
                        let guardrail = decl.read_guardrail::<D>(&name, info, body)?;
                        decl.guardrails.insert(name, guardrail);
                    }
                }
                "outside_writes" => decl.outside_writes = Some(read_outside_writes::<D>(v)?),
                "allow_paths" => decl.allow_paths = read_allow_paths::<D>(v)?,
                "report_outside_writes" => {
                    decl.report_outside_writes = v.as_bool().ok_or_else(|| {
                        D::Error::custom("harness.report_outside_writes must be true or false")
                    })?
                }
                "update_command" => match v.as_str().map(str::trim) {
                    Some(c) if !c.is_empty() && !c.chars().any(forbidden_in_command) => {
                        decl.update_command = Some(c.to_string())
                    }
                    _ => {
                        return Err(D::Error::custom(
                            "harness.update_command must be one line of printable text with no backtick",
                        ))
                    }
                },
                "limits" => decl.limits = Limits::read(v).map_err(D::Error::custom)?,
                other => decl.note_unknown_key(
                    "harness".to_string(),
                    other,
                    HARNESS_KEYS,
                    "which this build does not know (it reads adapters, instructions_file, guardrails, outside_writes, allow_paths, report_outside_writes, update_command, limits)",
                ),
            }
        }
        if !decl.allow_paths.is_empty() && decl.outside_writes() != OutsideWrites::Deny {
            decl.problems.push(format!(
                "harness.allow_paths is declared but harness.outside_writes is '{}', so it is read by nothing; it applies only with outside_writes: deny",
                decl.outside_writes().as_str()
            ));
        }
        Ok(decl)
    }
}

/// `acceptance.in_session` into `guardrail`.
fn read_in_session(guardrail: &mut Guardrail, val: &yaml_serde::Value) -> Result<(), String> {
    guardrail.in_session = Some(match val.as_str() {
        Some("refuse") => InSession::Refuse,
        Some("ask") => InSession::Ask,
        _ => return Err("harness.guardrails.acceptance.in_session must be refuse or ask".into()),
    });
    Ok(())
}

/// `post-command.base_match`: `info`, `warning` or `error`.
fn read_base_match(val: &yaml_serde::Value) -> Result<crate::report::FindingSeverity, String> {
    use crate::report::FindingSeverity as S;
    match val.as_str() {
        Some("info") => Ok(S::Info),
        Some("warning") => Ok(S::Warning),
        Some("error") => Ok(S::Error),
        _ => {
            Err("harness.guardrails.post-command.base_match must be info, warning or error".into())
        }
    }
}

/// `protected-paths.refuse_at_edit`: a list of non-blank path entries.
fn read_refuse_at_edit(val: &yaml_serde::Value) -> Result<Vec<String>, String> {
    const MUST: &str =
        "harness.guardrails.protected-paths.refuse_at_edit must be a list of non-blank paths";
    let list = val.as_sequence().ok_or(MUST)?;
    list.iter()
        .map(|e| match e.as_str().map(str::trim) {
            Some(p) if !p.is_empty() => Ok(p.to_string()),
            _ => Err(MUST.to_string()),
        })
        .collect()
}

/// `harness.adapters`: a list of non-blank adapter names.
fn read_adapters<'de, D: serde::Deserializer<'de>>(
    v: &yaml_serde::Value,
) -> Result<Vec<String>, D::Error> {
    use serde::de::Error;
    let list = v
        .as_sequence()
        .ok_or_else(|| D::Error::custom("harness.adapters must be a list of adapter names"))?;
    let mut adapters = Vec::new();
    for entry in list {
        match entry.as_str().map(str::trim) {
            Some(name) if !name.is_empty() => adapters.push(name.to_string()),
            _ => {
                return Err(D::Error::custom(
                    "harness.adapters must be a list of non-blank adapter names",
                ))
            }
        }
    }
    Ok(adapters)
}

/// `harness.outside_writes`: `allow`, `shared` or `deny`.
fn read_outside_writes<'de, D: serde::Deserializer<'de>>(
    v: &yaml_serde::Value,
) -> Result<OutsideWrites, D::Error> {
    match v.as_str() {
        Some("allow") => Ok(OutsideWrites::Allow),
        Some("shared") => Ok(OutsideWrites::Shared),
        Some("deny") => Ok(OutsideWrites::Deny),
        _ => Err(serde::de::Error::custom(
            "harness.outside_writes must be allow, shared or deny",
        )),
    }
}

/// `harness.allow_paths`: a list of absolute or `~`-relative directories.
fn read_allow_paths<'de, D: serde::Deserializer<'de>>(
    v: &yaml_serde::Value,
) -> Result<Vec<String>, D::Error> {
    use serde::de::Error;
    let list = v.as_sequence().ok_or_else(|| {
        D::Error::custom("harness.allow_paths must be a list of absolute or ~-relative directories")
    })?;
    let mut paths = Vec::new();
    for entry in list {
        match entry.as_str().map(str::trim) {
            Some(p) if p.starts_with('/') || p == "~" || p.starts_with("~/") => {
                paths.push(p.to_string())
            }
            _ => {
                return Err(D::Error::custom(
                    "harness.allow_paths entries must be absolute (/dir) or ~-relative (~/dir) directories",
                ))
            }
        }
    }
    Ok(paths)
}

impl Serialize for HarnessDecl {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = s.serialize_map(None)?;
        if !self.adapters.is_empty() {
            map.serialize_entry("adapters", &self.adapters)?;
        }
        if let Some(file) = &self.instructions_file {
            map.serialize_entry("instructions_file", file)?;
        }
        if let Some(mode) = self.outside_writes {
            map.serialize_entry("outside_writes", mode.as_str())?;
        }
        if !self.allow_paths.is_empty() {
            map.serialize_entry("allow_paths", &self.allow_paths)?;
        }
        if self.report_outside_writes {
            map.serialize_entry("report_outside_writes", &true)?;
        }
        if let Some(c) = &self.update_command {
            map.serialize_entry("update_command", c)?;
        }
        if !self.limits.is_empty() {
            map.serialize_entry("limits", &self.limits)?;
        }
        if !self.guardrails.is_empty() {
            let guardrails: BTreeMap<&str, yaml_serde::Value> = self
                .guardrails
                .iter()
                .map(|(name, g)| {
                    let mut body = yaml_serde::Mapping::new();
                    body.insert("enabled".into(), g.enabled.into());
                    if let Some(on) = g.on_unjudged {
                        body.insert("on_unjudged".into(), on.as_str().into());
                    }
                    if let Some(level) = g.version_notice {
                        let mut output = yaml_serde::Mapping::new();
                        output.insert("version".into(), level.as_str().into());
                        body.insert("output".into(), yaml_serde::Value::Mapping(output));
                    }
                    (name.as_str(), yaml_serde::Value::Mapping(body))
                })
                .collect();
            map.serialize_entry("guardrails", &guardrails)?;
        }
        map.end()
    }
}

/// The load-time check of `ADR-89` section 3: `acceptance` or
/// `protected-paths` enabled with no top-level `authority` is a gate with
/// nothing to enforce, so it is refused, naming the guardrail. So is one whose
/// table declares no gate of the kind it reads: `acceptance` reads the gates by
/// type and status, `protected-paths` the gates by path. Returns the message of
/// the first one found.
pub fn authority_problem(
    harness: &HarnessDecl,
    authority: Option<&crate::authority::AuthorityDecl>,
) -> Option<String> {
    for name in NEEDS_AUTHORITY {
        if !harness.enabled(name) {
            continue;
        }
        let Some(authority) = authority else {
            return Some(format!(
                "harness guardrail '{name}' is enabled but no top-level `authority` is declared, so it would enforce nothing and read as protection"
            ));
        };
        let (has, kind) = match *name {
            "acceptance" => (
                authority.has_status_gate(),
                "by type and status ({type, to, by})",
            ),
            _ => (authority.has_path_gate(), "by path ({paths, by})"),
        };
        if !has {
            return Some(format!(
                "harness guardrail '{name}' is enabled but authority.gates declares no gate {kind}, so it would enforce nothing and read as protection"
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(yaml: &str) -> Result<HarnessDecl, yaml_serde::Error> {
        yaml_serde::from_str(yaml)
    }

    #[test]
    fn refuse_at_edit_is_read_only_on_protected_paths_and_only_as_a_list_of_paths() {
        let h = parse("guardrails:\n  protected-paths: {enabled: true}\n").unwrap();
        assert_eq!(h.refuse_at_edit(), None);
        let h = parse(
            "guardrails:\n  protected-paths: {enabled: true, refuse_at_edit: [.github, ' .urzua/config.yaml ']}\n",
        )
        .unwrap();
        assert_eq!(
            h.refuse_at_edit(),
            Some(&[".github".to_string(), ".urzua/config.yaml".to_string()][..])
        );
        for bad in [
            "refuse_at_edit: .github",
            "refuse_at_edit: ['']",
            "refuse_at_edit: [[a]]",
        ] {
            let e = parse(&format!(
                "guardrails:\n  protected-paths: {{enabled: true, {bad}}}\n"
            ))
            .unwrap_err()
            .to_string();
            assert!(e.contains("refuse_at_edit must be a list"), "{bad}: {e}");
        }
        let h = parse("guardrails:\n  acceptance: {enabled: true, refuse_at_edit: [.github]}\n")
            .unwrap();
        assert_eq!(h.refuse_at_edit(), None);
        assert!(
            h.problems.iter().any(|p| p.contains("'refuse_at_edit'")),
            "{:?}",
            h.problems
        );
    }

    #[test]
    fn acceptance_asks_in_the_session_only_when_it_says_so() {
        let off = parse("guardrails:\n  acceptance: {enabled: true}\n").unwrap();
        assert_eq!(off.in_session(), InSession::Refuse);
        let on = parse("guardrails:\n  acceptance: {enabled: true, in_session: ask}\n").unwrap();
        assert_eq!(on.in_session(), InSession::Ask);
        assert!(on.problems.is_empty(), "{:?}", on.problems);
        let e = parse("guardrails:\n  acceptance: {enabled: true, in_session: yes}\n")
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("harness.guardrails.acceptance.in_session"),
            "{e}"
        );
        let other =
            parse("guardrails:\n  acceptance: {enabled: true, approval_minutes: 5}\n").unwrap();
        assert_eq!(other.unknown_keys.len(), 1);
    }

    #[test]
    fn a_declared_harness_reads_back_its_adapters_file_and_guardrails() {
        let h = parse(
            "adapters: [example-agent]\ninstructions_file: AGENTS.md\nguardrails:\n  editor-hook: {enabled: true, on_unjudged: deny}\n  session-start: {enabled: true}\n",
        )
        .unwrap();
        assert_eq!(h.adapters, ["example-agent"]);
        assert_eq!(h.instructions_file.as_deref(), Some("AGENTS.md"));
        assert!(h.enabled("editor-hook") && h.enabled("session-start"));
        assert!(!h.enabled("post-command"));
        assert_eq!(h.on_unjudged("editor-hook"), OnUnjudged::Deny);
        assert!(h.problems.is_empty(), "{:?}", h.problems);
    }

    #[test]
    fn on_unjudged_defaults_by_guardrail() {
        let h = parse(
            "guardrails:\n  editor-hook: {enabled: true}\n  acceptance: {enabled: true}\n  protected-paths: {enabled: true}\n",
        )
        .unwrap();
        assert_eq!(h.on_unjudged("editor-hook"), OnUnjudged::Allow);
        assert_eq!(h.on_unjudged("acceptance"), OnUnjudged::Deny);
        assert_eq!(h.on_unjudged("protected-paths"), OnUnjudged::Allow);
        assert_eq!(h.on_unjudged("session-start"), OnUnjudged::Allow);
    }

    #[test]
    fn protected_paths_on_unjudged_deny_overrides_its_allow_default() {
        let h = parse(
            "guardrails:\n  acceptance: {enabled: true}\n  protected-paths: {enabled: true, on_unjudged: deny}\n",
        )
        .unwrap();
        assert_eq!(h.on_unjudged("protected-paths"), OnUnjudged::Deny);
        assert_eq!(h.on_unjudged("acceptance"), OnUnjudged::Deny);
    }

    #[test]
    fn an_unknown_key_is_kept_as_a_problem_never_dropped() {
        let h = parse(
            "colour: blue\nguardrails:\n  session-start: {enabled: true, on_unjudged: deny}\n",
        )
        .unwrap();
        assert_eq!(h.problems.len(), 2, "{:?}", h.problems);
        assert!(h.problems.iter().any(|p| p.contains("'colour'")));
        assert!(h
            .problems
            .iter()
            .any(|p| p.contains("session-start") && p.contains("'on_unjudged'")));
    }

    #[test]
    fn an_unknown_guardrail_name_is_a_load_error_suggesting_the_nearest_name_observed_failing() {
        let e = parse("guardrails:\n  acceptence: {enabled: true}\n")
            .unwrap_err()
            .to_string();
        assert!(e.contains("'acceptence'"), "{e}");
        assert!(e.contains("did you mean 'acceptance'?"), "{e}");
        let e = parse("guardrails:\n  editor-hok: {enabled: true}\n")
            .unwrap_err()
            .to_string();
        assert!(e.contains("did you mean 'editor-hook'?"), "{e}");
        // Nothing near it: no guess, but the valid names are listed.
        let e = parse("guardrails:\n  teleport: {enabled: true}\n")
            .unwrap_err()
            .to_string();
        assert!(!e.contains("did you mean"), "{e}");
        assert!(e.contains("protected-paths"), "{e}");
    }

    #[test]
    fn a_malformed_value_is_a_load_error() {
        for bad in [
            "adapters: example-agent",
            "adapters: [\"\"]",
            "instructions_file: \"\"",
            "guardrails: [editor-hook]",
            "guardrails:\n  editor-hook: {enabled: yes-please}",
            "guardrails:\n  editor-hook: {enabled: true, on_unjudged: sometimes}",
            "guardrails:\n  editor-hook: on",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_gate_with_no_authority_names_the_guardrail() {
        let h = parse("guardrails:\n  acceptance: {enabled: true}\n").unwrap();
        let message = authority_problem(&h, None).expect("refused");
        assert!(message.contains("'acceptance'"), "{message}");
        let table = |gates: &str| {
            let v: yaml_serde::Value = yaml_serde::from_str(&format!(
                "deciders:\n  m: {{logins: [a]}}\ngates: {gates}\n"
            ))
            .unwrap();
            crate::authority::AuthorityDecl::from_value(&v).unwrap()
        };
        let by_status = table("[{type: adr, to: [Accepted], by: m}]");
        assert!(authority_problem(&h, Some(&by_status)).is_none());
        // A table with no gate of the kind the guardrail reads enforces nothing.
        let none = table("[]");
        let message = authority_problem(&h, Some(&none)).expect("refused");
        assert!(
            message.contains("'acceptance'") && message.contains("no gate"),
            "{message}"
        );
        let paths = parse("guardrails:\n  protected-paths: {enabled: true}\n").unwrap();
        assert!(authority_problem(&paths, Some(&by_status)).is_some());
        let off = parse("guardrails:\n  acceptance: {enabled: false}\n").unwrap();
        assert!(authority_problem(&off, None).is_none());
    }

    const BASE: &str = "schema_version: 2\nrecord_types:\n  adr:\n    dir: docs/adr\n    statuses: {values: [Proposed, Accepted]}\nrules:\n  header.required-fields: error\n";

    #[test]
    fn a_config_with_no_harness_key_declares_none() {
        let config = crate::config::parse(BASE).unwrap();
        assert!(config.harness.is_none() && config.authority.is_none());
    }

    #[test]
    fn a_config_enabling_a_gate_without_authority_does_not_load() {
        for gate in ["acceptance", "protected-paths"] {
            let cfg = format!("{BASE}harness:\n  guardrails:\n    {gate}: {{enabled: true}}\n");
            let err = crate::config::parse(&cfg).unwrap_err().to_string();
            assert!(err.contains(&format!("'{gate}'")), "{err}");
            assert!(err.contains("authority"), "{err}");
            // With the table declared the config loads.
            let gate = if gate == "acceptance" {
                "{type: adr, to: [Accepted], by: m}"
            } else {
                "{paths: [.agent-config], by: m}"
            };
            let ok = format!(
                "{cfg}authority:\n  deciders:\n    m: {{logins: [a]}}\n  gates: [{gate}]\n"
            );
            assert!(crate::config::parse(&ok).is_ok(), "{gate}");
        }
        // An off gate needs no table.
        let off = format!("{BASE}harness:\n  guardrails:\n    acceptance: {{enabled: false}}\n");
        assert!(crate::config::parse(&off).is_ok());
    }

    #[test]
    fn the_harness_key_round_trips_through_the_config() {
        let cfg = format!(
            "{BASE}harness:\n  adapters: [example-agent]\n  instructions_file: AGENTS.md\n  guardrails:\n    editor-hook: {{enabled: true, on_unjudged: deny}}\n"
        );
        let config = crate::config::parse(&cfg).unwrap();
        let again: HarnessDecl =
            yaml_serde::from_str(&yaml_serde::to_string(config.harness.as_ref().unwrap()).unwrap())
                .unwrap();
        assert_eq!(&again, config.harness.as_ref().unwrap());
    }
}

#[cfg(test)]
mod unknown_key_tests {
    use super::*;

    #[test]
    fn an_unknown_key_is_kept_structured_with_its_nearest_valid_key() {
        let h: HarnessDecl = yaml_serde::from_str(
            "adaptors: [x]\nguardrails:\n  session-start: {enabeld: true}\n  editor-hook: {enabled: true, on_unjudged: deny, colour: red}\n",
        )
        .unwrap();
        let find = |k: &str| h.unknown_keys.iter().find(|u| u.key == k).unwrap().clone();
        let top = find("adaptors");
        assert_eq!(top.subject, "harness");
        assert_eq!(top.nearest.as_deref(), Some("adapters"));
        let typo = find("enabeld");
        assert_eq!(typo.subject, "harness.guardrails.session-start");
        assert_eq!(typo.nearest.as_deref(), Some("enabled"));
        assert_eq!(typo.valid, ["enabled", "output"]);
        assert_eq!(find("colour").nearest, None);
        assert_eq!(h.unknown_keys.len(), h.problems.len());
    }
}

#[cfg(test)]
mod outside_writes_tests {
    use super::*;

    fn parse(yaml: &str) -> Result<HarnessDecl, yaml_serde::Error> {
        yaml_serde::from_str(yaml)
    }

    #[test]
    fn undeclared_acts_as_allow_and_each_value_reads_back() {
        let h = parse("guardrails:\n  editor-hook: {enabled: true}\n").unwrap();
        assert_eq!(h.outside_writes, None);
        assert_eq!(h.outside_writes(), OutsideWrites::Allow);
        assert!(h.any_enabled());
        for (text, mode) in [
            ("allow", OutsideWrites::Allow),
            ("shared", OutsideWrites::Shared),
            ("deny", OutsideWrites::Deny),
        ] {
            let h = parse(&format!("outside_writes: {text}\n")).unwrap();
            assert_eq!(h.outside_writes, Some(mode));
            assert!(h.problems.is_empty(), "{:?}", h.problems);
        }
    }

    #[test]
    fn an_unknown_value_or_a_relative_allow_path_is_a_load_error() {
        assert!(parse("outside_writes: sharde\n").is_err());
        assert!(parse("outside_writes: true\n").is_err());
        assert!(parse("outside_writes: deny\nallow_paths: [relative/dir]\n").is_err());
        assert!(parse("outside_writes: deny\nallow_paths: /tmp\n").is_err());
    }

    #[test]
    fn allow_paths_without_deny_is_reported_not_silently_ignored() {
        let h = parse("outside_writes: shared\nallow_paths: [\"~/scratch\", /tmp/x]\n").unwrap();
        assert_eq!(h.allow_paths, ["~/scratch", "/tmp/x"]);
        assert_eq!(h.problems.len(), 1, "{:?}", h.problems);
        let h = parse("outside_writes: deny\nallow_paths: [/tmp/x]\n").unwrap();
        assert!(h.problems.is_empty());
    }

    #[test]
    fn the_declaration_round_trips() {
        let h = parse("outside_writes: deny\nallow_paths: [\"~/s\"]\n").unwrap();
        let again: HarnessDecl = yaml_serde::from_str(&yaml_serde::to_string(&h).unwrap()).unwrap();
        assert_eq!(again, h);
    }
}

#[cfg(test)]
mod report_outside_writes_tests {
    use super::*;

    #[test]
    fn off_by_default_reads_a_boolean_and_refuses_anything_else() {
        let h: HarnessDecl = yaml_serde::from_str("outside_writes: allow\n").unwrap();
        assert!(!h.report_outside_writes);
        let h: HarnessDecl = yaml_serde::from_str("report_outside_writes: true\n").unwrap();
        assert!(h.report_outside_writes);
        assert!(h.problems.is_empty(), "{:?}", h.problems);
        assert!(yaml_serde::from_str::<HarnessDecl>("report_outside_writes: loud\n").is_err());
    }
}

#[cfg(test)]
mod version_notice_tests {
    use super::*;

    #[test]
    fn reads_the_notice_level_and_the_update_command() {
        let h: HarnessDecl = yaml_serde::from_str("outside_writes: allow\n").unwrap();
        assert_eq!(h.version_notice(), VersionNotice::Warning);
        assert_eq!(h.update_command, None);
        for (word, level) in [
            ("off", VersionNotice::Off),
            ("info", VersionNotice::Info),
            ("warning", VersionNotice::Warning),
        ] {
            let h: HarnessDecl = yaml_serde::from_str(&format!(
                "update_command: make urzua-install\nguardrails:\n  session-start: {{enabled: true, output: {{version: {word}}}}}\n"
            ))
            .unwrap();
            assert_eq!(h.version_notice(), level);
            assert_eq!(h.update_command.as_deref(), Some("make urzua-install"));
            assert!(h.problems.is_empty() && h.unknown_keys.is_empty());
        }
        let bad = "guardrails:\n  session-start: {enabled: true, output: {version: loud}}\n";
        assert!(yaml_serde::from_str::<HarnessDecl>(bad).is_err());
        let bad = "guardrails:\n  session-start: {enabled: true, output: {colour: info}}\n";
        assert!(yaml_serde::from_str::<HarnessDecl>(bad).is_err());
    }

    #[test]
    fn the_notice_level_and_the_update_command_survive_a_round_trip() {
        let h: HarnessDecl = yaml_serde::from_str(
            "update_command: make urzua-install\nguardrails:\n  session-start: {enabled: true, output: {version: info}}\n",
        )
        .unwrap();
        let again: HarnessDecl = yaml_serde::from_str(&yaml_serde::to_string(&h).unwrap()).unwrap();
        assert_eq!(again.update_command.as_deref(), Some("make urzua-install"));
        assert_eq!(again.version_notice(), VersionNotice::Info);
    }

    #[test]
    fn a_multi_line_update_command_is_a_load_error() {
        let bad = "update_command: \"make a\\nmake b\"\n";
        assert!(yaml_serde::from_str::<HarnessDecl>(bad).is_err());
    }

    #[test]
    fn an_update_command_with_a_control_line_separator_or_backtick_is_a_load_error() {
        for bad in ["a\\rb", "a\\u001bb", "a\\u2028b", "a\\u2029b", "a`b"] {
            let yaml = format!("update_command: \"{bad}\"\n");
            assert!(yaml_serde::from_str::<HarnessDecl>(&yaml).is_err(), "{bad}");
        }
        assert!(yaml_serde::from_str::<HarnessDecl>("update_command: ''\n").is_err());
    }
}
