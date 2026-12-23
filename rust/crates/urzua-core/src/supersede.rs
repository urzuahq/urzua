//! `urzua supersede <OLD> --with <NEW>` (`ADR-117`), the pure half: what each
//! record still lacks for NEW to have replaced OLD, or why it may not. What a
//! link is and who was accepted come from [`crate::supersession`], which
//! `relation.supersession-status` reads too; the command
//! (`urzua-cli`) reads and writes the files.

use crate::config::{Config, RelationRole, RevisionLogId, RevisionLogShape};
use crate::fix::Attestation;
use crate::line_edit::LineDoc;
use crate::record::Record;
use crate::report::{Failure, FailureKind, NextAction};
use crate::rules::{record_id, relation_field_name};
use crate::supersession::{Part, Standing, Supersessions};
use crate::values::RecordId;
use std::path::PathBuf;

/// What makes NEW's replacement of OLD complete: at most one write per record.
#[derive(Debug, Clone)]
pub struct Plan {
    /// NEW was not accepted yet, so OLD is left as it stands.
    pub proposal: bool,
    /// NEW first, so a run cut short between the two leaves the state
    /// `relation.supersession-status` reports.
    pub writes: Vec<Write>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Write {
    pub record: PathBuf,
    pub id: String,
    pub edits: Vec<Edit>,
    #[serde(skip)]
    pub record_type: String,
    /// What the write records, for its revision row.
    #[serde(skip)]
    says: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Edit {
    pub field: String,
    /// The 1-based line of the field; `0` when the edit adds it.
    pub line: usize,
    pub current_value: String,
    pub value: String,
    #[serde(skip)]
    kind: EditKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EditKind {
    Status,
    AddField,
    AppendId(String),
}

impl Write {
    /// The status this write moves the record to, when it moves it.
    pub fn moves_to(&self) -> Option<&str> {
        self.edits
            .iter()
            .find(|e| e.kind == EditKind::Status)
            .map(|e| e.value.as_str())
    }
}

/// The preview of `NEW replaced OLD`, by the records' ids.
pub fn preview_argv(old: &str, new: &str) -> Vec<String> {
    ["urzua", "supersede", old, "--with", new]
        .map(String::from)
        .to_vec()
}

/// What `new` having replaced `old` still needs, or the refusal. A plan with no
/// write means the records already say so.
pub fn plan<'a>(
    config: &'a Config,
    links: &Supersessions<'a>,
    old: &'a Record,
    new: &'a Record,
) -> Result<Plan, Failure> {
    let pair = Pair {
        config,
        links,
        old,
        new,
        old_id: id(old)?,
        new_id: id(new)?,
    };
    if old.path == new.path {
        return Err(Failure::usage(format!(
            "{} cannot replace itself: name the record that replaced it with --with",
            pair.old_id
        )));
    }
    let to = pair.superseded_status()?;
    let old_field = pair.link_field(old, new, Part::Replaced)?;
    let new_field = pair.link_field(new, old, Part::Replacement)?;
    let moves = links.standing(old) != Standing::Superseded;
    let proposal = pair.is_a_proposal(moves)?;
    if moves {
        pair.may_move(to)?;
    }
    pair.ends_with_a_replacement()?;
    let mut writes = vec![pair.write(new, new_field, (old, Part::Replacement), None, proposal)?];
    if !proposal {
        writes.push(pair.write(
            old,
            old_field,
            (new, Part::Replaced),
            moves.then_some(to),
            false,
        )?);
    }
    writes.retain(|w| !w.edits.is_empty());
    Ok(Plan { proposal, writes })
}

fn id(record: &Record) -> Result<String, Failure> {
    if record.header.is_unreadable() {
        return Err(Failure::usage(format!(
            "the header of {} cannot be read, so its status is not known: correct it first",
            record.path.display()
        )));
    }
    record_id(record).ok_or_else(|| {
        Failure::usage(format!(
            "{} has no id another record could name it by",
            record.path.display()
        ))
    })
}

struct Pair<'p, 'a> {
    config: &'a Config,
    links: &'p Supersessions<'a>,
    old: &'a Record,
    new: &'a Record,
    old_id: String,
    new_id: String,
}

impl<'a> Pair<'_, 'a> {
    fn status_field(&self, record: &Record) -> &'a str {
        relation_field_name(self.config, &record.record_type, RelationRole::Status)
    }

    fn status<'r>(&self, record: &'r Record) -> &'r str {
        record
            .header
            .get(self.status_field(record))
            .unwrap_or_default()
    }

    /// The status OLD's type declares to mean replaced.
    fn superseded_status(&self) -> Result<&str, Failure> {
        let record_type = &self.old.record_type;
        let computed = self
            .links
            .statuses(self.old)
            .and_then(|d| d.delivery.as_ref())
            .is_some_and(|d| d.items.is_some());
        if computed {
            return Err(Failure::with_next(
                FailureKind::Usage,
                format!(
                    "type '{record_type}' computes its status from a record's items (`statuses.delivery.items`), so no command sets it: waive each item a decision replaced with the category `items.superseded` names, and `urzua fix` writes the status of {}",
                    self.old_id
                ),
                NextAction::runs_as_printed(
                    ["urzua", "fix"],
                    "lists the statuses the items compute to",
                ),
            ));
        }
        self.links.superseded_status(self.old).ok_or_else(|| {
            Failure::config(format!(
                "type '{record_type}' declares no `statuses.superseded`, so nothing says which status means that another record replaced {}: declare the key in the configuration first",
                self.old_id
            ))
        })
    }

    /// The field `record`, which plays `part`, names `other` in.
    fn link_field(&self, record: &Record, other: &Record, part: Part) -> Result<&'a str, Failure> {
        let record_type = &record.record_type;
        let declared = |field: &&str| {
            self.config.record_types[record_type]
                .declared_fields()
                .contains(&crate::values::FieldName::new(*field))
        };
        let field = self.links.echo_field(record, part).filter(declared).ok_or_else(|| {
            Failure::config(format!(
                "type '{record_type}' declares no field in which {} could name {} as {}: name a declared one under `relation_fields.supersession`, or declare both sides of its `relation_pairs` entry",
                record.path.display(),
                other.path.display(),
                match part {
                    Part::Replacement => "the record it replaced",
                    Part::Replaced | Part::Either => "its replacement",
                }
            ))
        })?;
        if self.links.may_name(record, field, other) {
            return Ok(field);
        }
        Err(Failure::config(format!(
            "the configuration does not let {field} of a '{record_type}' record name a '{}' record, so {} and {} cannot be linked",
            other.record_type, self.old_id, self.new_id
        )))
    }

    /// Whether NEW is a proposal, or why it cannot replace a record.
    fn is_a_proposal(&self, moves: bool) -> Result<bool, Failure> {
        let (new, status) = (&self.new_id, self.status(self.new));
        let field = self.status_field(self.new);
        match self.links.standing(self.new) {
            Standing::Accepted | Standing::Superseded => Ok(false),
            Standing::OnceAccepted if moves => Err(Failure::usage(format!(
                "{new} is retired ({field} '{status}'), so {} may stand again: whether it does is a person's call, and the command does not move it",
                self.old_id
            ))),
            Standing::OnceAccepted => Ok(false),
            Standing::NeverAccepted if self.links.was_rejected(self.new) => {
                Err(Failure::usage(format!(
                    "{new} was rejected ({field} '{status}'), so it replaces nothing: if it names {}, remove that link",
                    self.old_id
                )))
            }
            Standing::NeverAccepted if self.links.superseded_status(self.new).is_none() => {
                Err(Failure::config(format!(
                    "{new} is not accepted yet ({field} '{status}') and its type '{}' declares no `statuses.superseded`, so `urzua check` would hold its one-sided link as an error: accept it first, or declare the key",
                    self.new.record_type
                )))
            }
            Standing::NeverAccepted => Ok(true),
            Standing::Unknown => Err(Failure::usage(format!(
                "{field} of {new} is '{status}', and type '{}' does not say whether that is an accepted status (`statuses.values` and `statuses.success`): nothing says {new} was accepted",
                self.new.record_type
            ))),
        }
    }

    /// Whether OLD's own type lets it move to `to` from where it stands.
    fn may_move(&self, to: &str) -> Result<(), Failure> {
        let (old, status) = (&self.old_id, self.status(self.old));
        let field = self.status_field(self.old);
        let standing = self.links.standing(self.old);
        let declared = self
            .links
            .statuses(self.old)
            .filter(|d| d.has_transitions());
        if self.links.may_be_superseded(self.old)
            && (standing == Standing::Accepted
                || declared.is_some() && standing != Standing::Unknown)
        {
            return Ok(());
        }
        Err(Failure::usage(match standing {
            Standing::Unknown => format!(
                "{field} of {old} is '{status}', which type '{}' does not declare: correct it first",
                self.old.record_type
            ),
            Standing::NeverAccepted => format!(
                "{old} was never accepted ({field} '{status}'), so there is no decision to replace: accept it first, or reject it"
            ),
            _ => format!(
                "the `transitions` of type '{}' do not allow a move from '{status}' to '{to}' (they allow {}), so {old} cannot be marked replaced as configured: declare that move, or remove the link if nothing replaced it",
                self.old.record_type,
                declared
                    .and_then(|d| d.transitions.get(status))
                    .filter(|next| !next.is_empty())
                    .map_or("nothing".to_string(), |next| next.join(", "))
            ),
        }))
    }

    /// Refuses links that contradict the ones written, and a NEW that is
    /// superseded by nothing: OLD would then lead to no replacement either.
    fn ends_with_a_replacement(&self) -> Result<(), Failure> {
        let (old, new) = (&self.old_id, &self.new_id);
        let superseded = self.links.standing(self.new) == Standing::Superseded;
        if superseded && !self.links.has_a_replacement(self.new, None) {
            return Err(Failure::usage(format!(
                "{new} is itself superseded and its links lead to no accepted record, so {old} would have no replacement either: complete {new} first (`urzua supersede {new} --with <the accepted record that replaced it>`)"
            )));
        }
        if self.links.was_replaced_by(self.new, self.old)
            || superseded && !self.links.has_a_replacement(self.new, Some(self.old))
        {
            return Err(Failure::usage(format!(
                "the links already say {old} replaced {new}, so {new} cannot also replace {old}: if they are backwards, remove them first"
            )));
        }
        Ok(())
    }

    /// The edits `record` needs: naming `other`, which plays `part` seen from it,
    /// in `field`, and moving to `to`. `part` is what `record` plays seen from
    /// `other`.
    fn write(
        &self,
        record: &Record,
        field: &str,
        (other, part): (&Record, Part),
        to: Option<&str>,
        proposal: bool,
    ) -> Result<Write, Failure> {
        let (own, named) = if record.path == self.old.path {
            (&self.old_id, &self.new_id)
        } else {
            (&self.new_id, &self.old_id)
        };
        let mut edits = Vec::new();
        if !self.links.names_back(record, &RecordId::new(named), part) {
            edits.push(link_edit(record, field, named)?);
        }
        if let Some(to) = to {
            let status_field = self.status_field(record);
            edits.push(Edit {
                field: status_field.to_string(),
                line: crate::fix::field_line(record, status_field),
                current_value: self.status(record).to_string(),
                value: to.to_string(),
                kind: EditKind::Status,
            });
        }
        let named = format!(
            "{named} ({} '{}')",
            self.status_field(other),
            self.status(other)
        );
        Ok(Write {
            record: record.path.clone(),
            id: own.clone(),
            record_type: record.record_type.clone(),
            says: match (part, proposal) {
                (Part::Replacement, true) => format!("proposes to supersede {named}"),
                (Part::Replacement, false) => format!("supersedes {named}"),
                _ => format!("superseded by {named}"),
            },
            edits,
        })
    }
}

fn link_edit(record: &Record, field: &str, named: &str) -> Result<Edit, Failure> {
    let stated = record.header.get(field);
    let current = stated.unwrap_or_default().trim();
    let value = crate::fix::value_with_ids(current, &[named]).ok_or_else(|| {
        Failure::usage(format!(
            "{field} of {} holds '{current}', which names no record: correct it by hand, the command does not overwrite it",
            record.path.display()
        ))
    })?;
    Ok(Edit {
        field: field.to_string(),
        line: crate::fix::field_line(record, field),
        current_value: current.to_string(),
        value,
        kind: match stated {
            Some(_) => EditKind::AppendId(named.to_string()),
            None => EditKind::AddField,
        },
    })
}

/// Why an `authority` gate reserves one of the plan's writes for someone other
/// than `attestation`: a status OLD moves to, or a protected path.
pub fn gate_refusal(
    config: &Config,
    plan: &Plan,
    attestation: Option<&Attestation>,
) -> Option<String> {
    let authority = config.authority.as_ref();
    plan.writes.iter().find_map(|w| {
        w.moves_to()
            .and_then(|to| {
                crate::authority::status_gate_refusal(authority, (&w.record_type, to), attestation)
            })
            .or_else(|| crate::authority::path_gate_refusal(authority, &w.record, attestation))
    })
}

/// Where a write's revision row goes, by its record's type.
pub struct Log<'a> {
    pub id: &'a RevisionLogId,
    pub shape: &'a RevisionLogShape,
    pub required: bool,
}

/// `content` with `write` applied and its revision row appended. A type that
/// requires no revision log takes the edits alone, as `urzua fix` applies a
/// repair to one.
pub fn apply(
    content: &str,
    write: &Write,
    log: &Log<'_>,
    today: &str,
    attestation: &Attestation,
    reason: &str,
) -> Result<String, String> {
    let mut doc = LineDoc::parse(content);
    for edit in &write.edits {
        match &edit.kind {
            EditKind::Status => {
                crate::fix::replace_stated(&mut doc, &edit.field, &edit.current_value, &edit.value)?
            }
            EditKind::AddField => {
                crate::fix::insert_header_field(&mut doc, &edit.field, &edit.value)?
            }
            EditKind::AppendId(id) => {
                crate::fix::append_ids(&mut doc, &edit.field, std::slice::from_ref(id))?
            }
        }
    }
    if log.required {
        let wrote: Vec<String> = write
            .edits
            .iter()
            .map(|e| match e.kind {
                EditKind::Status => {
                    format!("`{}` `{}` -> `{}`", e.field, e.current_value, e.value)
                }
                _ => format!("wrote `{}: {}`", e.field, e.value),
            })
            .collect();
        let row = format!(
            "Tool-authored (by {}): {}; {}. Reason: {reason}",
            attestation.label(),
            write.says,
            wrote.join(", ")
        );
        crate::fix::append_log_rows(
            &mut doc,
            log.id,
            log.shape,
            today,
            &[row],
            "record a supersession",
        )?;
    }
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fix::{ActorKind, IdentitySource};
    use crate::rules::{build_normalized_index, supersession_status};

    const STATES: [&str; 5] = ["Draft", "Live", "Refused", "Replaced", "Dropped"];
    const TRANSITIONS: &str =
        ", initial: [Draft], transitions: {Draft: [Live, Refused], Live: [Replaced, Dropped]}";

    /// Types `old` and `new`, linked by one two-way field or by two.
    fn config(two_fields: bool, transitions: &str) -> Config {
        crate::config::parse(&declared(two_fields, transitions)).unwrap()
    }

    fn declared(two_fields: bool, transitions: &str) -> String {
        let (fields, role, pair) = if two_fields {
            ("Replaces, Replaced-by", "Replaces", "relation_pairs:\n  - {name: replacement, forward: Replaces, inverse: Replaced-by, reciprocity: required}\n")
        } else {
            ("Swap", "Swap", "")
        };
        let types: String = ["old", "new"]
            .iter()
            .map(|t| format!("  {t}:\n    dir: docs/{t}\n    prefix: {}\n    required_fields: [State]\n    known_fields: [{fields}]\n    relation_fields: {{status: State, supersession: {role}}}\n    statuses: {{values: [Draft, Live, Refused, Replaced, Dropped], success: [Live], failure: [Refused, Replaced, Dropped], superseded: Replaced{transitions}}}\n", t.to_uppercase()))
            .collect();
        format!("schema_version: 2\nrecord_types:\n{types}{pair}")
    }

    #[derive(Clone)]
    struct File {
        id: &'static str,
        text: String,
    }

    fn file(id: &'static str, state: &str, fields: &str) -> File {
        File {
            id,
            text: format!("---\nState: {state}\n{fields}---\n# T\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Filed. | **structural** |\n"),
        }
    }

    fn records(files: &[File]) -> Vec<Record> {
        files
            .iter()
            .map(|f| {
                let prefix = f.id.split('-').next().unwrap();
                let kind = prefix.to_lowercase();
                Record::parse_with_shape_and_prefix(
                    format!("docs/{kind}/{}-x.md", f.id).into(),
                    kind.clone(),
                    &f.text,
                    Default::default(),
                    prefix.to_string(),
                )
            })
            .collect()
    }

    fn find<'r>(records: &'r [Record], id: &str) -> &'r Record {
        records
            .iter()
            .find(|r| record_id(r).as_deref() == Some(id))
            .unwrap()
    }

    fn planned(config: &Config, files: &[File], old: &str, new: &str) -> Result<Plan, String> {
        let records = records(files);
        let index = build_normalized_index(&records);
        let links = Supersessions::read(&records, config, &index);
        plan(config, &links, find(&records, old), find(&records, new)).map_err(|e| e.message)
    }

    /// Runs the command: the ids written, or the refusal.
    fn supersede(
        config: &Config,
        files: &mut [File],
        old: &str,
        new: &str,
    ) -> Result<Vec<String>, String> {
        let plan = planned(config, files, old, new)?;
        let by = Attestation::new("t", IdentitySource::Asserted, ActorKind::Agent);
        for write in &plan.writes {
            let f = files.iter_mut().find(|f| f.id == write.id).unwrap();
            let log = Log {
                id: &config.revision_log_id(&write.record_type),
                shape: &config.revision_log_shape(&write.record_type),
                required: true,
            };
            f.text = apply(&f.text, write, &log, "2026-02-02", &by, "asked").unwrap();
        }
        Ok(plan.writes.into_iter().map(|w| w.id).collect())
    }

    /// Each finding of `relation.supersession-status`: its variant, the record it
    /// is on and the command its action carries.
    fn found(config: &Config, files: &[File]) -> Vec<(&'static str, String, Option<Vec<String>>)> {
        let records = records(files);
        let index = build_normalized_index(&records);
        supersession_status(&records, config, &index)
            .1
            .into_iter()
            .map(|f| {
                let on = records.iter().find(|r| r.path == f.file).unwrap();
                (
                    f.action_source.variant,
                    record_id(on).unwrap(),
                    f.action_source.target.argv.clone(),
                )
            })
            .collect()
    }

    fn unlinked(file: &File) -> File {
        let state = file
            .text
            .lines()
            .find(|l| l.starts_with("State: "))
            .unwrap()
            .trim_start_matches("State: ")
            .to_string();
        super::tests::file(file.id, &state, "")
    }

    /// Follows every command the rule prints, one at a time, and returns what is
    /// still reported. A command that clears nothing would never end.
    fn settle(config: &Config, files: &mut [File]) -> Vec<(&'static str, String)> {
        for _ in 0..=files.len() {
            let findings = found(config, files);
            let Some(argv) = findings.iter().find_map(|(_, _, argv)| argv.clone()) else {
                return findings.into_iter().map(|(v, on, _)| (v, on)).collect();
            };
            let [_, _, old, _, new] = argv.as_slice() else {
                panic!("{argv:?}")
            };
            assert_eq!(argv, preview_argv(old, new));
            supersede(config, files, old, new).unwrap();
            assert!(
                planned(config, files, old, new).unwrap().writes.is_empty(),
                "a second run writes nothing"
            );
            assert!(
                found(config, files).iter().all(|(_, on, _)| on != old),
                "the command clears the state it was printed for"
            );
        }
        panic!("the printed commands do not end");
    }

    /// Every state the rule reports is one the command clears, or a link to
    /// remove or a status to correct.
    fn holds(config: &Config, files: &[File]) {
        let mut files = files.to_vec();
        let shown: Vec<String> = files
            .iter()
            .map(|f| f.text.lines().take(4).collect::<Vec<_>>().join(" "))
            .collect();
        for (variant, on) in settle(config, &mut files) {
            let at = files.iter().position(|f| f.id == on).unwrap();
            match variant {
                "superseded-side-unknown" => {
                    let cleared = files.iter().map(|f| f.id).any(|other| {
                        other != on && {
                            let mut one = files.clone();
                            supersede(config, &mut one, &on, other).is_ok()
                                && found(config, &one)
                                    .iter()
                                    .all(|(_, reported, _)| *reported != on)
                        }
                    });
                    assert!(cleared, "{on}: {shown:?}");
                }
                "superseded-status-not-reachable" => {
                    let without: Vec<File> = files.iter().map(unlinked).collect();
                    assert!(
                        found(config, &without).iter().all(|(_, r, _)| *r != on),
                        "removing the links clears {on}: {shown:?}"
                    );
                }
                "superseded-without-replacement" => {
                    files[at] = unlinked(&files[at]);
                    let mut one = files.clone();
                    one.push(file("OLD-9", "Live", ""));
                    supersede(config, &mut one, &on, "OLD-9").unwrap();
                    assert!(
                        found(config, &one).iter().all(|(_, r, _)| *r != on),
                        "naming an accepted record clears {on}: {shown:?}"
                    );
                }
                other => panic!("{other} is left on {on}: {shown:?}"),
            }
        }
    }

    #[test]
    fn every_state_the_rule_reports_for_two_records_has_a_way_out() {
        for two_fields in [true, false] {
            let config = config(two_fields, TRANSITIONS);
            let fields: &[&str] = if two_fields {
                &["Replaces", "Replaced-by"]
            } else {
                &["Swap"]
            };
            let named = |bits: usize, other: &str| -> String {
                fields
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| bits & (1 << i) != 0)
                    .map(|(_, f)| format!("{f}: {other}\n"))
                    .collect()
            };
            let written = 1 << fields.len();
            for a in STATES {
                for b in STATES {
                    for bits in 0..written * written {
                        holds(
                            &config,
                            &[
                                file("OLD-1", a, &named(bits % written, "OLD-2")),
                                file("OLD-2", b, &named(bits / written, "OLD-1")),
                            ],
                        );
                    }
                }
            }
        }
    }

    /// `old` links with a pair, `new` with a two-way field or the pair too, and
    /// `new` declares the key or not.
    #[test]
    fn every_state_reported_across_two_differently_declared_types_has_a_way_out() {
        for (new_two_way, new_key) in [(true, true), (true, false), (false, false)] {
            let text = declared(true, TRANSITIONS);
            let at = text.find("  new:\n").unwrap();
            let end = text.find("relation_pairs:").unwrap();
            let mut new = text[at..end].to_string();
            if new_two_way {
                new = new
                    .replace("[Replaces, Replaced-by]", "[Swap]")
                    .replace("supersession: Replaces", "supersession: Swap");
            }
            if !new_key {
                new = new.replace(", superseded: Replaced", "");
            }
            let config =
                crate::config::parse(&format!("{}{new}{}", &text[..at], &text[end..])).unwrap();
            let new_fields: &[&str] = if new_two_way {
                &["Swap"]
            } else {
                &["Replaces", "Replaced-by"]
            };
            let named = |fields: &[&str], bits: usize, other: &str| -> String {
                fields
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| bits & (1 << i) != 0)
                    .map(|(_, f)| format!("{f}: {other}\n"))
                    .collect()
            };
            for a in STATES {
                for b in STATES {
                    for bits in 0..16 {
                        holds(
                            &config,
                            &[
                                file(
                                    "OLD-1",
                                    a,
                                    &named(&["Replaces", "Replaced-by"], bits % 4, "NEW-2"),
                                ),
                                file("NEW-2", b, &named(new_fields, bits / 4, "OLD-1")),
                            ],
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_state_the_rule_reports_for_three_records_has_a_way_out() {
        for (two_fields, field) in [(true, "Replaces"), (true, "Replaced-by"), (false, "Swap")] {
            let config = config(two_fields, TRANSITIONS);
            let ids = ["OLD-1", "OLD-2", "OLD-3"];
            for n in 0..5 * 5 * 5 * 27 {
                let (states, links) = (n / 27, n % 27);
                let files: Vec<File> = (0..3)
                    .map(|i| {
                        let state = STATES[states / 5usize.pow(i as u32) % 5];
                        let link = match links / 3usize.pow(i as u32) % 3 {
                            0 => String::new(),
                            step => format!("{field}: {}\n", ids[(i + step) % 3]),
                        };
                        file(ids[i], state, &link)
                    })
                    .collect();
                holds(&config, &files);
            }
        }
    }

    #[test]
    fn a_proposal_writes_only_its_own_link_and_its_acceptance_writes_the_rest() {
        for (two_fields, forward, inverse) in
            [(true, "Replaces", "Replaced-by"), (false, "Swap", "Swap")]
        {
            let config = config(two_fields, TRANSITIONS);
            let mut files = [file("OLD-1", "Live", ""), file("OLD-2", "Draft", "")];
            let before = files[0].text.clone();
            assert_eq!(
                supersede(&config, &mut files, "OLD-1", "OLD-2"),
                Ok(vec!["OLD-2".to_string()])
            );
            assert_eq!(files[0].text, before);
            assert!(files[1].text.contains(&format!("\n{forward}: OLD-1\n")));
            assert!(files[1].text.contains("proposes to supersede OLD-1"));
            files[1].text = files[1].text.replace("State: Draft", "State: Live");
            assert_eq!(
                supersede(&config, &mut files, "OLD-1", "OLD-2"),
                Ok(vec!["OLD-1".to_string()])
            );
            assert!(files[0].text.contains("State: Replaced\n"));
            assert!(files[0].text.contains(&format!("\n{inverse}: OLD-2\n")));
        }
    }

    #[test]
    fn a_replacement_may_be_of_another_type_and_a_second_one_goes_beside_the_first() {
        let config = config(true, TRANSITIONS);
        let mut files = [
            file("OLD-1", "Live", ""),
            file("NEW-2", "Live", ""),
            file("OLD-3", "Live", ""),
        ];
        assert_eq!(
            supersede(&config, &mut files, "OLD-1", "NEW-2")
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            supersede(&config, &mut files, "OLD-1", "OLD-3")
                .unwrap()
                .len(),
            2
        );
        assert!(
            files[0].text.contains("\nReplaced-by: NEW-2, OLD-3\n"),
            "{}",
            files[0].text
        );
        assert!(found(&config, &files).is_empty());
    }

    #[test]
    fn a_retired_replacement_completes_a_superseded_record_and_moves_no_accepted_one() {
        let config = config(true, TRANSITIONS);
        let mut files = [file("OLD-1", "Replaced", ""), file("OLD-2", "Dropped", "")];
        assert_eq!(
            supersede(&config, &mut files, "OLD-1", "OLD-2")
                .unwrap()
                .len(),
            2
        );
        let files = [file("OLD-1", "Live", ""), file("OLD-2", "Dropped", "")];
        let why = planned(&config, &files, "OLD-1", "OLD-2").unwrap_err();
        assert!(why.contains("OLD-2 is retired"), "{why}");
    }

    #[test]
    fn a_state_that_cannot_be_completed_is_refused_with_its_reason() {
        let config = config(true, TRANSITIONS);
        for (old, new, says) in [
            (("Live", ""), ("Refused", ""), "OLD-2 was rejected"),
            (
                ("Dropped", ""),
                ("Live", ""),
                "do not allow a move from 'Dropped' to 'Replaced'",
            ),
            (("Draft", ""), ("Live", ""), "OLD-1 was never accepted"),
            (("Refused", ""), ("Live", ""), "OLD-1 was never accepted"),
            (("Draft", ""), ("Draft", ""), "OLD-1 was never accepted"),
            (("Unheard-of", ""), ("Live", ""), "does not declare"),
            (("Live", ""), ("Unheard-of", ""), "does not say"),
            (
                ("Live", "Replaces: OLD-2\n"),
                ("Live", ""),
                "already say OLD-1 replaced OLD-2",
            ),
            (("Live", ""), ("Replaced", ""), "complete OLD-2 first"),
            (
                ("Live", "Replaced-by: see the notes\n"),
                ("Live", ""),
                "names no record",
            ),
        ] {
            let files = [file("OLD-1", old.0, old.1), file("OLD-2", new.0, new.1)];
            let why = planned(&config, &files, "OLD-1", "OLD-2").unwrap_err();
            assert!(why.contains(says), "{says}: {why}");
        }
        let why = planned(&config, &[file("OLD-1", "Live", "")], "OLD-1", "OLD-1").unwrap_err();
        assert!(why.contains("cannot replace itself"), "{why}");
    }

    #[test]
    fn a_two_way_link_whose_only_accepted_end_is_old_is_not_turned_round() {
        let config = config(false, TRANSITIONS);
        let files = [
            file("OLD-1", "Live", "Swap: OLD-2\n"),
            file("OLD-2", "Replaced", "Swap: OLD-1\n"),
        ];
        let why = planned(&config, &files, "OLD-1", "OLD-2").unwrap_err();
        assert!(why.contains("already say OLD-1 replaced OLD-2"), "{why}");
    }

    #[test]
    fn a_type_with_no_transitions_moves_only_an_accepted_record() {
        let config = config(true, "");
        let new = file("OLD-2", "Live", "");
        let from = |state: &str| {
            planned(
                &config,
                &[file("OLD-1", state, ""), new.clone()],
                "OLD-1",
                "OLD-2",
            )
        };
        assert_eq!(from("Live").unwrap().writes.len(), 2);
        assert!(from("Draft").unwrap_err().contains("never accepted"));
        let rejected = [file("OLD-1", "Live", ""), file("OLD-2", "Refused", "")];
        let why = planned(&config, &rejected, "OLD-1", "OLD-2").unwrap_err();
        assert!(why.contains("OLD-2 was rejected"), "{why}");
    }

    #[test]
    fn declared_transitions_may_let_a_proposal_be_superseded() {
        let config = config(
            true,
            ", initial: [Draft], transitions: {Draft: [Live, Refused, Replaced], Live: [Replaced, Dropped]}",
        );
        let files = [file("OLD-1", "Draft", ""), file("OLD-2", "Live", "")];
        assert_eq!(
            planned(&config, &files, "OLD-1", "OLD-2")
                .unwrap()
                .writes
                .len(),
            2
        );
    }

    #[test]
    fn a_value_is_edited_in_the_form_it_is_written_in() {
        let config = config(true, TRANSITIONS);
        for (state, link, wrote) in [
            (
                "'Live'",
                "Replaced-by: —\n",
                "State: 'Replaced'\nReplaced-by: OLD-2\n",
            ),
            (
                "\"Live\"",
                "Replaced-by: '—'\n",
                "State: \"Replaced\"\nReplaced-by: 'OLD-2'\n",
            ),
            (
                "Live",
                "Replaced-by:\n",
                "State: Replaced\nReplaced-by: OLD-2\n",
            ),
            (
                "Live",
                "Replaced-by: [OLD-3]\n",
                "State: Replaced\nReplaced-by: [OLD-3, OLD-2]\n",
            ),
        ] {
            let mut files = [
                file("OLD-1", state, link),
                file("OLD-2", "Live", "Replaces: OLD-1\n"),
            ];
            supersede(&config, &mut files, "OLD-1", "OLD-2").unwrap();
            assert!(files[0].text.contains(wrote), "{}", files[0].text);
        }
    }
}
