//! `diff.decider-required` (`ADR-89` section 4, `MILE-200`): a gated move of a
//! record's status, or a change under a gated path, needs host evidence that
//! names a login in the gate's decider group.
//!
//! The evidence is authorship (`pr-author`) or a current approval
//! (`pr-approver`), read from the actors file the gate action writes. It is
//! never fetched here. With a single maintainer every pull request an agent
//! opens under the maintainer's token is authored by a decider, so this rule
//! cannot tell an agent from the maintainer: what it gives is a recorded trail
//! and, where a second human or a distinct agent identity exists, a check that
//! means something.

use super::*;
use crate::authority::{Actors, AuthorityDecl, BaseAuthority, DeciderTable, EvidenceKind, Gate};
use crate::config::RelationRole;
use crate::report::{census_paths, Needs, Outcome};

/// What the actors file says, in words, for the kinds of evidence the table
/// accepts.
fn evidence_text(authority: &AuthorityDecl, actors: &Actors) -> String {
    let parts: Vec<String> = authority
        .evidence
        .iter()
        .map(|kind| match kind {
            EvidenceKind::PrAuthor => match &actors.pr_author {
                Some(a) => format!("the pull request author is '{a}'"),
                None => "the pull request author is not known".to_string(),
            },
            EvidenceKind::PrApprover => {
                if actors.approvers.is_empty() {
                    "no approval is current for the head commit".to_string()
                } else {
                    format!(
                        "the current approvers are {}",
                        actors
                            .approvers
                            .iter()
                            .map(|a| format!("'{a}'"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
        })
        .collect();
    parts.join("; ")
}

fn kinds_text(authority: &AuthorityDecl) -> String {
    authority
        .evidence
        .iter()
        .map(|k| k.as_str())
        .collect::<Vec<_>>()
        .join(" or ")
}

/// Who made the change, as far as the run can tell: the actors file the host
/// wrote, else, only where `require_evidence` is on and the configuration asks
/// the person in the agent session (`ADR-102`), the changed records that carry
/// a receipt row for the move they make. A receipt row is text in the record:
/// anything able to edit the record can write it, so it lowers the finding to
/// `info` and says so, and CI, which has the actors file, never reads it.
#[derive(Clone, Copy, Default)]
pub struct DeciderEvidence<'a> {
    pub actors: Option<&'a Actors>,
    pub receipts: Option<&'a HashSet<PathBuf>>,
    /// The caller marked this a run that should have an actors file
    /// (`--actors-expected`, `MILE-375`).
    pub actors_expected: bool,
    /// The base revision's judge's answer for each changed protected path it
    /// was asked about (`MILE-439`); `None` where no judge ran.
    pub judged: Option<&'a PathJudgements>,
}

/// The base revision's protected-paths judge's answer for one changed path
/// (`MILE-439`): `allowed` only on its `allow` verdict, and the line the rule
/// reports either way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathJudgement {
    pub allowed: bool,
    pub line: String,
}

/// The judge's answers, by changed path.
pub type PathJudgements = std::collections::BTreeMap<PathBuf, PathJudgement>;

/// One gated change found in the diff.
struct Gated<'a> {
    path: &'a Path,
    gate: &'a Gate,
    /// What changed, for the message: a status move or a protected path.
    what: String,
    variant: &'static str,
}

/// The status a changed record holds now, by its type's declared status field.
fn current_status<'r>(record: &'r Record, config: &Config) -> Option<&'r str> {
    let field = relation_field_name(config, &record.record_type, RelationRole::Status);
    crate::authority::gate_status(&record.header, field)
}

/// What the merge base says about the records the diff touches: each changed
/// record's committed status, and the records the diff deletes.
#[derive(Clone, Copy)]
pub struct BaseHistory<'a> {
    pub committed: Option<&'a HashMap<PathBuf, CommittedStatus>>,
    /// The merge base's header of each changed record it holds and could read
    /// (in place, or the copy a rename pairs with).
    pub headers: Option<&'a CommittedHeaders>,
    pub deleted: &'a [DeletedRecord],
}

/// The merge base's header of each changed record, by its head path.
pub type CommittedHeaders = HashMap<PathBuf, crate::header::Header>;

/// A record the diff deletes, as the merge base held it (`ADR-89` amendment of
/// 2026-11-10, deletions). The caller leaves out a record that pairs as a
/// rename (the same `Stable-Id` and record id still exists in the head), so
/// every entry here is a record that is gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedRecord {
    pub path: PathBuf,
    pub record_type: String,
    /// Its `Status` at the base; `None` where the base copy has no readable one.
    pub status: Option<String>,
}

fn gated_changes<'a>(
    paths: &[&'a PathBuf],
    records: &'a [Record],
    config: &Config,
    authority: &'a AuthorityDecl,
    history: &BaseHistory<'a>,
) -> Vec<Gated<'a>> {
    let BaseHistory {
        committed, deleted, ..
    } = *history;
    let mut out = Vec::new();
    for d in deleted {
        let Some(status) = d.status.as_deref() else {
            continue;
        };
        let field = relation_field_name(config, &d.record_type, RelationRole::Status);
        for gate in authority.status_gates(&d.record_type, status) {
            out.push(Gated {
                path: &d.path,
                gate,
                what: format!("the record was deleted while {field} was '{status}'"),
                variant: "gated-deletion-without-decider",
            });
        }
    }
    for path in paths {
        if let Some(record) = records.iter().find(|r| &r.path == *path) {
            if let Some(status) = current_status(record, config) {
                let field = relation_field_name(config, &record.record_type, RelationRole::Status);
                for gate in authority.status_gates(&record.record_type, status) {
                    let what = match committed.and_then(|c| c.get(&record.path)) {
                        Some(CommittedStatus::Status(old))
                            if crate::authority::same_status(old, status) =>
                        {
                            continue
                        }
                        Some(CommittedStatus::Status(old)) => {
                            format!("{field} moved from '{old}' to '{status}'")
                        }
                        Some(CommittedStatus::New) => {
                            format!("the record is new and starts at {field} '{status}'")
                        }
                        Some(CommittedStatus::Unreadable | CommittedStatus::Present) | None => format!(
                            "{field} is '{status}' and the merge base's copy could not be read, so it is treated as a move"
                        ),
                    };
                    out.push(Gated {
                        path,
                        gate,
                        what,
                        variant: "gated-move-without-decider",
                    });
                }
            }
        }
        out.extend(leaving_gated(path, records, config, authority, committed));
        out.extend(created_gated(path, records, authority, history));
        for gate in authority.gates.iter().filter(|g| g.is_path_gate()) {
            if gate.paths.iter().any(|e| path_matches_entry(path, e)) {
                out.push(Gated {
                    path,
                    gate,
                    what: "a protected path changed".to_string(),
                    variant: "gated-path-without-decider",
                });
            }
        }
    }
    out
}

/// How a changed record a creation gate matches came to be in the diff.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CreationChange {
    /// The merge base does not hold it, or its copy there could not be read.
    New,
    /// The merge base holds it (in place or renamed) in a copy no creation
    /// gate matched, or whose header could not be read.
    IntoMatch,
    /// The merge base holds it in a copy a creation gate already matched.
    WhileMatching,
}

impl CreationChange {
    /// How the record at `path` changed with respect to `gate`, and that in
    /// words for the message.
    fn of(path: &Path, gate: &Gate, history: &BaseHistory<'_>) -> (Self, &'static str) {
        let base_header = history.headers.and_then(|h| h.get(path));
        match history.committed.and_then(|c| c.get(path)) {
            Some(CommittedStatus::New) => (Self::New, "the record is new"),
            Some(CommittedStatus::Unreadable) | None => (
                Self::New,
                "the merge base's copy could not be read, so the record is treated as new",
            ),
            Some(CommittedStatus::Status(_) | CommittedStatus::Present) => match base_header {
                Some(h) if gate.created.as_ref().is_some_and(|c| c.matches(h)) => (
                    Self::WhileMatching,
                    "the record matched the gate at the merge base and was changed",
                ),
                Some(_) => (
                    Self::IntoMatch,
                    "the record did not match the gate at the merge base and now does",
                ),
                None => (
                    Self::IntoMatch,
                    "the merge base holds the record but its header could not be read, so it is treated as not matching there",
                ),
            },
        }
    }
}

/// A changed record whose head copy a creation gate matches (`ADR-113` item
/// 3): added, edited or renamed (by `Stable-Id`), whether or not its base copy
/// matched, so extending a gated waiver's `Expires` needs a decider as filing
/// it did. A deleted record is not here: deleting a waiver brings its finding
/// back. A base copy that could not be read is treated as new.
fn created_gated<'a>(
    path: &'a PathBuf,
    records: &'a [Record],
    authority: &'a AuthorityDecl,
    history: &BaseHistory<'_>,
) -> Vec<Gated<'a>> {
    let Some(record) = records.iter().find(|r| &r.path == path) else {
        return Vec::new();
    };
    authority
        .creation_gates_over(&record.record_type, &record.header)
        .map(|gate| Gated {
            path,
            gate,
            what: CreationChange::of(path, gate, history).1.to_string(),
            variant: "gated-creation-without-decider",
        })
        .collect()
}

/// One line per type a creation gate in `table` names: how many changed
/// records of it were examined, how many a creation gate matches, and how many
/// of those were gated, by how they changed, so a run that examined none is
/// visible (`SPEC-1`).
fn creation_gate_notes(
    paths: &[&PathBuf],
    records: &[Record],
    judged: &Judged<'_>,
    gated: &[Gated<'_>],
    history: &BaseHistory<'_>,
) -> Vec<String> {
    let table = judged.table;
    let suffix = judged.label.map(|l| format!(" ({l})")).unwrap_or_default();
    table
        .creation_gated_types()
        .into_iter()
        .map(|ty| {
            let changed: Vec<&Record> = paths
                .iter()
                .filter_map(|p| records.iter().find(|r| &r.path == *p))
                .filter(|r| r.record_type == ty)
                .collect();
            let matched = changed
                .iter()
                .filter(|r| table.creation_gates_over(ty, &r.header).next().is_some())
                .count();
            let mut flagged: HashMap<&Path, CreationChange> = HashMap::new();
            for g in gated
                .iter()
                .filter(|g| g.variant == "gated-creation-without-decider")
                .filter(|g| changed.iter().any(|r| r.path.as_path() == g.path))
            {
                flagged
                    .entry(g.path)
                    .or_insert(CreationChange::of(g.path, g.gate, history).0);
            }
            let count = |k: CreationChange| flagged.values().filter(|v| **v == k).count();
            format!(
                "creation gate on type '{ty}'{suffix}: examined {} new or changed record(s), {matched} match a creation gate, {} of them gated ({} new, {} changed into a match, {} changed while matching)",
                changed.len(),
                flagged.len(),
                count(CreationChange::New),
                count(CreationChange::IntoMatch),
                count(CreationChange::WhileMatching),
            )
        })
        .collect()
}

/// A changed record that held a gate's status at the merge base and no longer
/// does (`ADR-89` amendment of 2026-11-14, leaving a gate): blanked, its header
/// stripped, or moved to a status that gate does not name. Its outcome is a
/// deletion's, so it is judged by the same gate. A move to another status the
/// same gate names is the move `gated_changes` already judges.
fn leaving_gated<'a>(
    path: &'a PathBuf,
    records: &[Record],
    config: &Config,
    authority: &'a AuthorityDecl,
    committed: Option<&HashMap<PathBuf, CommittedStatus>>,
) -> Vec<Gated<'a>> {
    let Some(CommittedStatus::Status(old)) = committed.and_then(|c| c.get(path)) else {
        return Vec::new();
    };
    let Some(record) = records.iter().find(|r| &r.path == path) else {
        return Vec::new();
    };
    let field = relation_field_name(config, &record.record_type, RelationRole::Status);
    let now = current_status(record, config);
    authority
        .gates
        .iter()
        .filter(|gate| {
            gate.record_type.as_deref() == Some(record.record_type.as_str())
                && gate.to.iter().any(|t| crate::authority::same_status(t, old))
                && !now.is_some_and(|s| gate.to.iter().any(|t| crate::authority::same_status(t, s)))
        })
        .map(|gate| Gated {
            path,
            gate,
            what: match now {
                Some(now) => format!(
                    "{field} moved from '{old}' to '{now}', out of the gate's statuses"
                ),
                None => format!(
                    "{field} was '{old}' and is now missing or blank (the record was blanked or its header stripped)"
                ),
            },
            variant: "gated-departure-without-decider",
        })
        .collect()
}

/// One table a run judges against, and what to call it in a message: `None`
/// under `head` alone, so that mode's findings read as they always have.
struct Judged<'a> {
    table: &'a AuthorityDecl,
    label: Option<&'static str>,
    /// The commit that holds the table, `None` when none is known to.
    commit: Option<&'a str>,
}

/// The base revision's table, and the commits that hold it and the head's. A
/// commit is `None` where none is known to hold the table that is judged, and
/// on a run that is not a `--base` one.
#[derive(Debug, Clone, Copy)]
pub struct CommittedTables<'a> {
    pub base: &'a BaseAuthority,
    pub base_commit: Option<&'a str>,
    pub head_commit: Option<&'a str>,
}

impl<'a> CommittedTables<'a> {
    /// The base's table with no commit named for either.
    pub fn of(base: &'a BaseAuthority) -> Self {
        CommittedTables {
            base,
            base_commit: None,
            head_commit: None,
        }
    }
}

/// The tables `mode` judges against. A base with no config or no `authority`
/// names no decider and no gate, so a branch cut before the table existed could
/// declare its own and have it waved through: that base is no table to judge
/// against, and the head table is judged instead (the caller says so in a
/// notice). Under `Outside` the head table is the caller's own file, and an
/// `Unreadable` base reaches here only where the run does not judge a diff by it.
fn judged_tables<'a>(
    mode: DeciderTable,
    head: &'a AuthorityDecl,
    tables: CommittedTables<'a>,
) -> Vec<Judged<'a>> {
    let head_j = |label| Judged {
        table: head,
        label,
        commit: tables.head_commit,
    };
    let base_j = |table| Judged {
        table,
        label: Some("the base revision's table"),
        commit: tables.base_commit,
    };
    match (mode, tables.base) {
        (DeciderTable::Head, _) => vec![head_j(None)],
        (_, BaseAuthority::Absent) => vec![head_j(Some("the head's table"))],
        (_, BaseAuthority::Outside | BaseAuthority::Unreadable) => vec![head_j(None)],
        (DeciderTable::Base, BaseAuthority::Declared(table)) => vec![base_j(table)],
        (DeciderTable::Both, BaseAuthority::Declared(table)) => {
            vec![head_j(Some("the head's table")), base_j(table)]
        }
    }
}

/// The authority tables `diff.decider-required` judges a diff against, as it
/// selects them from the head's table and the base revision's.
pub fn tables_in_force<'a>(
    head: &'a AuthorityDecl,
    base: &'a BaseAuthority,
) -> Vec<&'a AuthorityDecl> {
    judged_tables(head.effective_table(base), head, CommittedTables::of(base))
        .into_iter()
        .map(|j| j.table)
        .collect()
}

fn finding_for(
    g: &Gated<'_>,
    judged: &Judged<'_>,
    actors: Option<&Actors>,
    required: bool,
    unmarked_expected: bool,
    receipt: bool,
) -> Option<Finding> {
    let group = &g.gate.by;
    let gate_text = match judged.label {
        Some(label) => format!("{}, in {label}", g.gate.describe()),
        None => g.gate.describe(),
    };
    let receipt =
        receipt && actors.is_none() && required && g.variant == "gated-move-without-decider";
    let (message, declared_severity) = match (actors, receipt) {
        (Some(actors), _) if judged.table.satisfied(g.gate, actors) => return None,
        (None, true) => (
            format!(
                "{}: {} (gate: {gate_text}), and the record carries a revision-log row recording the move as approved in an agent session: not verified (it is text in the record), and the pull request check, with the actors file, decides whether a login in the decider group '{group}' made it",
                g.path.display(),
                g.what,
            ),
            Some(FindingSeverity::Info),
        ),
        (Some(actors), _) => (
            format!(
                "{}: {} (gate: {gate_text}), and {} -- none is in the decider group '{group}' (evidence accepted: {})",
                g.path.display(),
                g.what,
                evidence_text(judged.table, actors),
                kinds_text(judged.table)
            ),
            None,
        ),
        (None, _) => (
            format!(
                "{}: {} (gate: {gate_text}), but no --actors file was given, so who made it is not known and the decider group '{group}' cannot be checked; run `urzua check --base REF --actors FILE` (the gate action writes FILE){}",
                g.path.display(),
                g.what,
                if unmarked_expected {
                    "; require_evidence is 'expected' and this run was not marked --actors-expected, so the missing file is not held against it (a pull-request run of the gate action marks it)"
                } else {
                    ""
                },
            ),
            (!required).then_some(FindingSeverity::Info),
        ),
    };
    let mut finding = Finding::new(
        RULE_DIFF_DECIDER_REQUIRED,
        FindingSeverity::Error,
        g.path.to_path_buf(),
        ActionSource::new(g.variant),
        message,
    )
    .declared_opt(declared_severity);
    finding.needs = judged
        .commit
        .and_then(|commit| Needs::resolved(group, judged.table.logins(g.gate), commit));
    Some(finding)
}

/// A gated move or protected-path change whose author or current approvers are
/// not in the gate's group (`ADR-89` section 4). `changed` is `None` on a run
/// with no `--base`: the rule then reports not-applicable, never clean. With no
/// `actors` file a gated change is reported as `info`, or as an error under
/// `require_evidence`, so an absent input is never a silent pass.
///
/// Which table is the gate's is `authority.decider_table` (`ADR-89` amendment
/// of 2026-11-09): `head` (undeclared) reads the checkout's, `base` reads the
/// base revision's, `both` judges each gated change under both.
///
/// A record the diff deletes (`deleted`) while its base `Status` is one a gate
/// names is a gated move too, judged the same way.
pub fn decider_required(
    changed: Option<&[PathBuf]>,
    records: &[Record],
    config: &Config,
    history: &BaseHistory<'_>,
    evidence: DeciderEvidence<'_>,
    tables: CommittedTables<'_>,
    opts: &DeciderRequiredOpts,
) -> (RuleExecution, Vec<Finding>) {
    let DeciderEvidence {
        actors,
        receipts,
        actors_expected,
        judged: path_judgements,
    } = evidence;
    let required = opts.require_evidence.required(actors_expected);
    let unmarked_expected =
        opts.require_evidence == crate::config::RequireEvidence::Expected && !actors_expected;
    const RULE_ID: &str = RULE_DIFF_DECIDER_REQUIRED;
    let (Some(changed), Some(head)) = (changed, config.authority.as_ref()) else {
        return not_applicable(RULE_ID);
    };
    let mut paths: Vec<&PathBuf> = changed.iter().collect();
    paths.sort();
    paths.dedup();
    let mode = head.effective_table(tables.base);
    let mut findings = Vec::new();
    let mut gated_paths: HashSet<&Path> = HashSet::new();
    let mut notes = Vec::new();
    for judged in judged_tables(mode, head, tables) {
        let gated = gated_changes(&paths, records, config, judged.table, history);
        notes.extend(creation_gate_notes(
            &paths, records, &judged, &gated, history,
        ));
        for g in &gated {
            gated_paths.insert(g.path);
            // A protected path the base revision's judge allowed needs no
            // decider; a status, deletion or creation gate on it still does.
            let allowed = path_judgements
                .and_then(|j| j.get(g.path))
                .is_some_and(|j| j.allowed);
            if allowed && g.variant == "gated-path-without-decider" {
                continue;
            }
            let receipt = receipts.is_some_and(|r| r.contains(g.path));
            findings.extend(finding_for(
                g,
                &judged,
                actors,
                required,
                unmarked_expected,
                receipt,
            ));
        }
    }
    if let Some(judgements) = path_judgements {
        notes.extend(
            paths
                .iter()
                .filter_map(|p| judgements.get(*p))
                .map(|j| j.line.clone()),
        );
    }
    let (population, examined) = census_paths(paths, |path| {
        if gated_paths.contains(path.as_path()) {
            Outcome::Examined
        } else {
            Outcome::Absent
        }
    });
    (
        RuleExecution::ran(RULE_ID, population, Vec::new())
            .with_examined_paths(examined)
            .with_info_notes(notes),
        findings,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        crate::config::parse(
            "schema_version: 2\nrecord_types:\n  adr:\n    dir: docs/adr\n    statuses: {values: [Proposed, Accepted, Rejected]}\nauthority:\n  deciders:\n    m: {logins: [alice]}\n  gates:\n    - {type: adr, to: [Accepted], by: m}\n    - {paths: [.agent-config], by: m}\n",
        )
        .unwrap()
    }

    fn adr(status: &str) -> Record {
        Record::parse(
            PathBuf::from("docs/adr/ADR-1-a.md"),
            "adr".to_string(),
            &format!("---\nStatus: {status}\n---\n# ADR-1: T\n"),
        )
    }

    fn committed(c: CommittedStatus) -> HashMap<PathBuf, CommittedStatus> {
        HashMap::from([(PathBuf::from("docs/adr/ADR-1-a.md"), c)])
    }

    fn actors(author: &str) -> Actors {
        Actors {
            pr_author: Some(author.to_string()),
            approvers: vec![],
        }
    }

    fn run(
        changed: &[&str],
        status: &str,
        base: CommittedStatus,
        who: Option<&Actors>,
        require: bool,
    ) -> (RuleExecution, Vec<Finding>) {
        let changed: Vec<PathBuf> = changed.iter().map(PathBuf::from).collect();
        decider_required(
            Some(&changed),
            &[adr(status)],
            &config(),
            &BaseHistory {
                committed: Some(&committed(base)),
                headers: None,
                deleted: &[],
            },
            DeciderEvidence {
                actors: who,
                receipts: None,
                actors_expected: false,
                judged: None,
            },
            CommittedTables::of(&BaseAuthority::Absent),
            &DeciderRequiredOpts {
                require_evidence: if require {
                    crate::config::RequireEvidence::Always
                } else {
                    crate::config::RequireEvidence::Never
                },
            },
        )
    }

    const REC: &str = "docs/adr/ADR-1-a.md";

    #[test]
    fn no_diff_is_not_applicable_not_clean() {
        let (exec, findings) = decider_required(
            None,
            &[],
            &config(),
            &BaseHistory {
                committed: None,
                headers: None,
                deleted: &[],
            },
            DeciderEvidence::default(),
            CommittedTables::of(&BaseAuthority::Absent),
            &DeciderRequiredOpts::default(),
        );
        assert_eq!(exec.status, RuleStatus::NotApplicable);
        assert!(findings.is_empty());
    }

    #[test]
    fn a_decider_author_passes_and_anyone_else_is_an_error() {
        let base = || CommittedStatus::Status("Proposed".into());
        let (_, ok) = run(&[REC], "Accepted", base(), Some(&actors("Alice")), false);
        assert!(ok.is_empty());
        let (exec, bad) = run(&[REC], "Accepted", base(), Some(&actors("mallory")), false);
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].declared_severity, None);
        assert!(bad[0].message.contains("'mallory'") && bad[0].message.contains("'m'"));
        let pop = exec.population.unwrap();
        assert_eq!(pop.examined(), 1);
    }

    #[test]
    fn a_status_that_did_not_move_or_is_not_gated_is_not_judged() {
        let (_, f) = run(
            &[REC],
            "Accepted",
            CommittedStatus::Status("Accepted".into()),
            Some(&actors("mallory")),
            false,
        );
        assert!(
            f.is_empty(),
            "an Accepted record edited in place is not a move"
        );
        let (_, f) = run(
            &[REC],
            "Proposed",
            CommittedStatus::Status("Accepted".into()),
            Some(&actors("mallory")),
            false,
        );
        // Leaving a gate is a gated move (`ADR-89`, amendment of 2026-11-14).
        assert_eq!(f.len(), 1, "an un-accept is a gated departure: {f:?}");
        assert!(f[0].message.contains("moved from 'Accepted' to 'Proposed'"));
        let (_, f) = run(
            &[REC],
            "",
            CommittedStatus::Status("Accepted".into()),
            Some(&actors("mallory")),
            false,
        );
        assert_eq!(f.len(), 1, "a blanked status is a gated departure: {f:?}");
        assert!(f[0].message.contains("missing or blank"));
        let (_, f) = run(
            &[REC],
            "Proposed",
            CommittedStatus::Status("Accepted".into()),
            Some(&actors("alice")),
            false,
        );
        assert!(f.is_empty(), "a decider may un-accept");
        let (_, f) = run(
            &[REC],
            "Proposed",
            CommittedStatus::Status("Proposed".into()),
            Some(&actors("mallory")),
            false,
        );
        assert!(f.is_empty(), "Proposed to Proposed is not gated");
        let (_, f) = run(
            &["docs/other.md"],
            "Accepted",
            CommittedStatus::New,
            Some(&actors("mallory")),
            false,
        );
        assert!(f.is_empty(), "the record is not in the diff");
    }

    #[test]
    fn a_new_record_and_an_unreadable_base_count_as_a_move() {
        for base in [CommittedStatus::New, CommittedStatus::Unreadable] {
            let (_, f) = run(&[REC], "Accepted", base, Some(&actors("mallory")), false);
            assert_eq!(f.len(), 1);
        }
    }

    #[test]
    fn a_protected_path_needs_the_group() {
        let (_, f) = run(
            &[".agent-config/settings.json"],
            "Proposed",
            CommittedStatus::Status("Proposed".into()),
            Some(&actors("mallory")),
            false,
        );
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].action_source.variant, "gated-path-without-decider");
        let (_, f) = run(
            &[".agent-config/settings.json"],
            "Proposed",
            CommittedStatus::Status("Proposed".into()),
            Some(&actors("alice")),
            false,
        );
        assert!(f.is_empty());
    }

    #[test]
    fn no_actors_is_info_unless_evidence_is_required() {
        let base = || CommittedStatus::Status("Proposed".into());
        let (_, f) = run(&[REC], "Accepted", base(), None, false);
        assert_eq!(f[0].declared_severity, Some(FindingSeverity::Info));
        assert!(f[0].message.contains("--actors"));
        let (_, f) = run(&[REC], "Accepted", base(), None, true);
        assert_eq!(f[0].declared_severity, None);
    }

    fn run_evidence(
        require_evidence: crate::config::RequireEvidence,
        actors_expected: bool,
    ) -> Vec<Finding> {
        let changed = [PathBuf::from(REC)];
        decider_required(
            Some(&changed),
            &[adr("Accepted")],
            &config(),
            &BaseHistory {
                committed: Some(&committed(CommittedStatus::Status("Proposed".into()))),
                headers: None,
                deleted: &[],
            },
            DeciderEvidence {
                actors: None,
                receipts: None,
                actors_expected,
                judged: None,
            },
            CommittedTables::of(&BaseAuthority::Absent),
            &DeciderRequiredOpts { require_evidence },
        )
        .1
    }

    #[test]
    fn an_unmarked_run_under_expected_says_the_rule_is_expected() {
        use crate::config::RequireEvidence;
        let f = run_evidence(RequireEvidence::Expected, false);
        assert_eq!(f[0].declared_severity, Some(FindingSeverity::Info));
        assert!(
            f[0].message.contains("require_evidence is 'expected'")
                && f[0].message.contains("not marked --actors-expected"),
            "{}",
            f[0].message
        );
        let f = run_evidence(RequireEvidence::Expected, true);
        assert_eq!(f[0].declared_severity, None);
        assert!(
            !f[0].message.contains("require_evidence is"),
            "{}",
            f[0].message
        );
        let f = run_evidence(RequireEvidence::Never, false);
        assert_eq!(f[0].declared_severity, Some(FindingSeverity::Info));
        assert!(
            !f[0].message.contains("require_evidence is"),
            "{}",
            f[0].message
        );
    }

    fn deleted(status: Option<&str>) -> Vec<DeletedRecord> {
        vec![DeletedRecord {
            path: PathBuf::from(REC),
            record_type: "adr".into(),
            status: status.map(str::to_string),
        }]
    }

    fn run_deleted(status: Option<&str>, who: &Actors) -> Vec<Finding> {
        decider_required(
            Some(&[PathBuf::from(REC)]),
            &[],
            &config(),
            &BaseHistory {
                committed: Some(&HashMap::new()),
                headers: None,
                deleted: &deleted(status),
            },
            DeciderEvidence {
                actors: Some(who),
                receipts: None,
                actors_expected: false,
                judged: None,
            },
            CommittedTables::of(&BaseAuthority::Absent),
            &DeciderRequiredOpts::default(),
        )
        .1
    }

    #[test]
    fn deleting_a_record_at_a_gated_status_is_a_gated_move() {
        let f = run_deleted(Some("Accepted"), &actors("mallory"));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].action_source.variant, "gated-deletion-without-decider");
        assert!(f[0].message.contains("deleted while Status was 'Accepted'"));
        assert!(run_deleted(Some("Accepted"), &actors("alice")).is_empty());
        assert!(run_deleted(Some("accepted"), &actors("mallory")).len() == 1);
        assert!(run_deleted(Some("Proposed"), &actors("mallory")).is_empty());
        assert!(run_deleted(None, &actors("mallory")).is_empty());
    }

    #[test]
    fn every_change_to_a_record_a_creation_gate_matches_is_gated() {
        let config = crate::config::parse(
            "schema_version: 2\nrecord_types:\n  waiver:\n    dir: docs/waiver\n    required_fields: [Rule]\nauthority:\n  deciders:\n    m: {logins: [alice]}\n  gates:\n    - {type: waiver, created: {Rule: r}, by: m}\n",
        )
        .unwrap();
        let path = PathBuf::from("docs/waiver/WAIVER-1-a.md");
        let record = Record::parse(path.clone(), "waiver".into(), "---\nRule: r\n---\n# W\n");
        let base_header = |rule: &str| {
            Record::parse(
                path.clone(),
                "waiver".into(),
                &format!("---\nRule: {rule}\n---\n# W\n"),
            )
            .header
        };
        let run = |base: CommittedStatus, header: Option<&str>, who: &str| {
            let headers: CommittedHeaders = header
                .map(|h| (path.clone(), base_header(h)))
                .into_iter()
                .collect();
            decider_required(
                Some(std::slice::from_ref(&path)),
                std::slice::from_ref(&record),
                &config,
                &BaseHistory {
                    committed: Some(&HashMap::from([(path.clone(), base)])),
                    headers: Some(&headers),
                    deleted: &[],
                },
                DeciderEvidence {
                    actors: Some(&actors(who)),
                    receipts: None,
                    actors_expected: false,
                    judged: None,
                },
                CommittedTables::of(&BaseAuthority::Absent),
                &DeciderRequiredOpts::default(),
            )
        };
        for (base, header, kind, what) in [
            (CommittedStatus::New, None, "1 new, 0", "the record is new"),
            (
                CommittedStatus::Unreadable,
                None,
                "1 new, 0",
                "treated as new",
            ),
            (
                CommittedStatus::Present,
                Some("other"),
                "0 new, 1",
                "now does",
            ),
            (
                CommittedStatus::Present,
                None,
                "0 new, 1",
                "could not be read",
            ),
            (
                CommittedStatus::Status("Open".into()),
                Some("other"),
                "0 new, 1",
                "now does",
            ),
            (
                CommittedStatus::Present,
                Some("r"),
                "0 new, 0",
                "matched the gate at the merge base and was changed",
            ),
        ] {
            let (exec, f) = run(base.clone(), header, "mallory");
            assert_eq!(f.len(), 1, "{base:?} {header:?}");
            assert_eq!(f[0].action_source.variant, "gated-creation-without-decider");
            assert!(f[0].message.contains(what), "{}", f[0].message);
            let while_matching = usize::from(header == Some("r"));
            assert_eq!(
                exec.info_notes,
                vec![format!("creation gate on type 'waiver': examined 1 new or changed record(s), 1 match a creation gate, 1 of them gated ({kind} changed into a match, {while_matching} changed while matching)")]
            );
            assert!(run(base, header, "alice").1.is_empty());
        }
    }

    #[test]
    fn a_case_variant_of_a_gated_status_is_still_gated() {
        for status in ["accepted", "ACCEPTED", " Accepted "] {
            let (_, f) = run(
                &[REC],
                status,
                CommittedStatus::Status("Proposed".into()),
                Some(&actors("mallory")),
                false,
            );
            assert_eq!(f.len(), 1, "{status}");
        }
        let (_, f) = run(
            &[REC],
            "accepted",
            CommittedStatus::Status("Accepted".into()),
            Some(&actors("mallory")),
            false,
        );
        assert!(f.is_empty(), "a case-only difference is not a move");
    }
}
