//! `urzua init` greenfield mode (SPEC-5, MILE-114): a repository with no
//! records yet chooses which types to govern. Each selected built-in profile is
//! written out into `config.yaml` as ordinary, visible rules -- never referenced
//! by name -- and a starter template per type into `.urzua/templates/`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::header::HeaderShape;
use urzua_core::report::FailureKind;
use urzua_core::report::{CouldNotRun, Notice, NoticeSeverity, ReportStatus};
use yaml_serde::{Mapping, Value};

use crate::checked_write::Writer;
use crate::commands::init::{
    assemble_config, is_hidden_path, is_record_shaped, proposed_rules_mapping,
    withheld_rule_notices, InitContext, InitReport, ProposedRecordType, NOTICE_INIT_SCAN,
};
use crate::emit;

/// The default layout root: a type `adr` lives in `docs/adr`.
const DEFAULT_ROOT: &str = "docs";

/// One status a profile's lifecycle can leave from, and where it may go.
type Transition = (&'static str, &'static [&'static str]);

/// A built-in profile: the per-type half of RFC-1's core+profile model. Every
/// value here is written into the config verbatim, so an adopter who disagrees
/// edits a visible line.
pub(crate) struct Profile {
    pub(crate) name: &'static str,
    /// The id prefix, when it is not the upper-cased name.
    id_prefix: Option<&'static str>,
    /// Required header fields after the status field (named by the status
    /// role's default, never a literal here), including the role the type is
    /// accountable to.
    required_fields: &'static [&'static str],
    /// Status vocabulary: the first value is the state `urzua new` writes.
    values: &'static [&'static str],
    success: &'static [&'static str],
    failure: &'static [&'static str],
    implementable: &'static [&'static str],
    transitions: &'static [Transition],
    /// The field `new` fills with the record's title, when not the H1 alone.
    title_field: Option<&'static str>,
    /// A type whose records carry a `Version` moved by a revision log.
    versioned: bool,
    template: &'static str,
    /// Records are folders read from this entry file (`layout: folder`).
    folder_entry: Option<&'static str>,
    /// The id is the record's name, not a number (`identity: {from: name}`).
    name_ids: bool,
    /// The header's `name` field must equal that id (`identity.field`).
    name_field: bool,
    /// Header fields beyond the required ones; `new` always writes `Stable-Id`.
    known_fields: &'static [&'static str],
    /// `field_formats` entries: field, then `pattern`, `forbid_pattern`, `max_length`.
    formats: &'static [FieldFormat],
    structure: Structure,
}

/// What a profile declares beyond its header: the relationship fields, the
/// sections a record must carry and an unversioned revision log. Each is
/// written only when the profile names it.
pub(crate) struct Structure {
    /// Fields holding clean record references (`pointer_fields`).
    pointer_fields: &'static [&'static str],
    /// Fields holding prose that names a record (`narrative_fields`).
    narrative_fields: &'static [&'static str],
    /// Level-two headings every record carries (`sections.required`).
    required_sections: &'static [&'static str],
    /// A revision log with no version bump (a versioned type has both).
    revision_log: bool,
    /// Every status a new record may carry, when it is more than the first
    /// value (`statuses.initial`).
    initial: &'static [&'static str],
    /// The statuses that claim work has started (`statuses.progress`).
    progress: &'static [&'static str],
    /// The dependency relation as a forward field and the inverse it is read
    /// back through; a declared acyclic pair that `roadmap` orders.
    sequencing: Option<(&'static str, &'static str)>,
    /// The status that means another record replaced this one
    /// (`statuses.superseded`), whose link fields are [`SUPERSESSION`].
    superseded: Option<&'static str>,
}

/// The fields two records of one type link a replacement with: from the
/// replacement to what it replaced, and back.
const SUPERSESSION: (&str, &str) = ("Supersedes", "Superseded-by");

impl Structure {
    const NONE: Structure = Structure {
        pointer_fields: &[],
        narrative_fields: &[],
        required_sections: &[],
        revision_log: false,
        initial: &[],
        progress: &[],
        sequencing: None,
        superseded: None,
    };

    /// A type whose records one another replace (`ADR-117` part 5): two fields,
    /// so the old side is never a guess.
    const REPLACEABLE: Structure = Structure {
        pointer_fields: &[SUPERSESSION.0, SUPERSESSION.1],
        superseded: Some("Superseded"),
        ..Structure::NONE
    };

    fn declares_relations(&self) -> bool {
        !self.pointer_fields.is_empty() || !self.narrative_fields.is_empty()
    }
}

/// The shape an open-valued field must have (`field_formats`).
pub(crate) struct FieldFormat {
    field: &'static str,
    pattern: Option<&'static str>,
    forbid_pattern: Option<&'static str>,
    max_length: Option<u64>,
}

pub(crate) const PROFILES: &[Profile] = &[
    Profile {
        name: "adr",
        id_prefix: None,
        required_fields: &["Date", "Author", "Deciders", "Stable-Id"],
        values: &["Proposed", "Accepted", "Rejected", "Superseded"],
        success: &["Accepted"],
        failure: &["Rejected", "Superseded"],
        implementable: &["Accepted"],
        transitions: &[
            ("Proposed", &["Accepted", "Rejected"]),
            ("Accepted", &["Superseded"]),
        ],
        title_field: None,
        versioned: false,
        template: ADR_TEMPLATE,
        folder_entry: None,
        name_ids: false,
        name_field: false,
        known_fields: &[SUPERSESSION.0, SUPERSESSION.1],
        formats: &[],
        structure: Structure::REPLACEABLE,
    },
    Profile {
        name: "rfc",
        id_prefix: None,
        required_fields: &["Date", "Author", "Stable-Id"],
        values: &["Draft", "Discussion", "Accepted", "Rejected", "Superseded"],
        success: &["Accepted"],
        failure: &["Rejected", "Superseded"],
        implementable: &["Accepted"],
        transitions: &[
            ("Draft", &["Discussion", "Accepted", "Rejected"]),
            ("Discussion", &["Accepted", "Rejected"]),
            ("Accepted", &["Superseded"]),
        ],
        title_field: None,
        versioned: false,
        template: RFC_TEMPLATE,
        folder_entry: None,
        name_ids: false,
        name_field: false,
        known_fields: &[SUPERSESSION.0, SUPERSESSION.1],
        formats: &[],
        structure: Structure::REPLACEABLE,
    },
    Profile {
        name: "spec",
        id_prefix: None,
        required_fields: &["Date", "Version", "Author", "Subject", "Stable-Id"],
        values: &["Draft", "Accepted", "Shipped"],
        success: &["Accepted", "Shipped"],
        failure: &[],
        implementable: &["Accepted", "Shipped"],
        transitions: &[("Draft", &["Accepted"]), ("Accepted", &["Shipped"])],
        title_field: Some("Subject"),
        versioned: true,
        template: SPEC_TEMPLATE,
        folder_entry: None,
        name_ids: false,
        name_field: false,
        known_fields: &[],
        formats: &[],
        structure: Structure::NONE,
    },
    // Provisional: RFC-1 leaves open whether a PRD fits the core+profile model.
    Profile {
        name: "prd",
        id_prefix: None,
        required_fields: &["Date", "Author", "Owner", "Stable-Id"],
        values: &["Draft", "Review", "Approved", "Rejected", "Superseded"],
        success: &["Approved"],
        failure: &["Rejected", "Superseded"],
        implementable: &["Approved"],
        transitions: &[
            ("Draft", &["Review"]),
            ("Review", &["Approved", "Rejected"]),
            ("Approved", &["Superseded"]),
        ],
        title_field: None,
        versioned: false,
        template: PRD_TEMPLATE,
        folder_entry: None,
        name_ids: false,
        name_field: false,
        known_fields: &[SUPERSESSION.0, SUPERSESSION.1],
        formats: &[],
        structure: Structure::REPLACEABLE,
    },
    // `MILE-376`: planned work. `Blocked-on` is prose; the other relations are
    // clean references. Done is held to a `Done means` section, not to evidence.
    Profile {
        name: "milestone",
        id_prefix: Some("MILE"),
        required_fields: &["Date", "Author", "Stable-Id"],
        values: &["Planned", "InProgress", "Done", "WontDo"],
        success: &["Done"],
        failure: &["WontDo"],
        implementable: &["Planned", "InProgress", "Done"],
        transitions: &[
            ("Planned", &["InProgress", "Done", "WontDo"]),
            ("InProgress", &["Planned", "Done", "WontDo"]),
            ("Done", &["Planned", "InProgress"]),
        ],
        title_field: None,
        versioned: false,
        template: MILESTONE_TEMPLATE,
        folder_entry: None,
        name_ids: false,
        name_field: false,
        known_fields: &["Implements", "Depends-on", "Blocks", "Blocked-on"],
        formats: &[],
        structure: Structure {
            pointer_fields: &["Implements", "Depends-on", "Blocks"],
            narrative_fields: &["Blocked-on"],
            required_sections: &["Done means"],
            revision_log: true,
            initial: &["Planned", "Done"],
            progress: &["InProgress", "Done"],
            sequencing: Some(("Depends-on", "Blocks")),
            superseded: None,
        },
    },
    // `RFC-52`: a folder record read from `SKILL.md`, named by its folder.
    Profile {
        name: "skill",
        id_prefix: None,
        required_fields: &["name", "description"],
        values: &[],
        success: &[],
        failure: &[],
        implementable: &[],
        transitions: &[],
        title_field: None,
        versioned: false,
        template: SKILL_TEMPLATE,
        folder_entry: Some("SKILL.md"),
        name_ids: true,
        name_field: true,
        known_fields: &["Stable-Id"],
        formats: &[
            FieldFormat {
                field: "name",
                pattern: Some("^[a-z0-9]+(-[a-z0-9]+)*$"),
                forbid_pattern: None,
                max_length: Some(64),
            },
            FieldFormat {
                field: "description",
                pattern: None,
                forbid_pattern: Some("<[A-Za-z/]"),
                max_length: Some(1024),
            },
        ],
        structure: Structure::NONE,
    },
    // `RFC-52`: one markdown file per command, named by its file.
    Profile {
        name: "command",
        id_prefix: None,
        required_fields: &["description"],
        values: &[],
        success: &[],
        failure: &[],
        implementable: &[],
        transitions: &[],
        title_field: None,
        versioned: false,
        template: COMMAND_TEMPLATE,
        folder_entry: None,
        name_ids: true,
        name_field: true,
        known_fields: &["name", "Stable-Id"],
        formats: &[],
        structure: Structure::NONE,
    },
];

/// The revision log every built-in template ships, with its first row: the
/// tools append to it (`fix --apply`, `reverify --apply`), and `urzua new`
/// dates the row.
macro_rules! revision_log {
    () => {
        "
> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | YYYY-MM-DD | Initial record. | **structural** |
"
    };
}

const ADR_TEMPLATE: &str = concat!(
    "---
Stable-Id: assigned by `urzua new`; never written by hand
Status: Proposed | Accepted | Rejected | Superseded
Date: YYYY-MM-DD
Author: name
Deciders: name(s)
Supersedes:
Superseded-by:
---
# NNNN — Title

## Context

The situation forcing a decision: what is true, what constraints apply, what breaks if nothing
changes.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A | | |
| B | | |

## Decision

The choice, already made. A direction still open for comment is an RFC, not an ADR.

## Consequences

What becomes true, easier, harder or newly required, including the bad ones.
",
    revision_log!()
);

const RFC_TEMPLATE: &str = concat!(
    "---
Stable-Id: assigned by `urzua new`; never written by hand
Status: Draft | Discussion | Accepted | Rejected | Superseded
Date: YYYY-MM-DD
Author: name
Supersedes:
Superseded-by:
---
# NNNN — Title

## Summary

The proposal in brief.

## Motivation

What problem this solves, with the evidence for it.

## Proposal

The design, concrete enough to review.

## Open questions

What is genuinely unresolved.
",
    revision_log!()
);

const SPEC_TEMPLATE: &str = concat!(
    "---
Stable-Id: assigned by `urzua new`; never written by hand
Status: Draft | Accepted | Shipped
Date: YYYY-MM-DD
Version: '0.1'
Author: name
Subject: one line on what this specification covers
---
# SPEC-N — Title

## Purpose

What this specification covers and why it exists.
",
    revision_log!()
);

const PRD_TEMPLATE: &str = concat!(
    "---
Stable-Id: assigned by `urzua new`; never written by hand
Status: Draft | Review | Approved | Rejected | Superseded
Date: YYYY-MM-DD
Author: name
Owner: name
Supersedes:
Superseded-by:
---
# NNNN — Title

## Problem

Who has it, and the evidence that it is real.

## Goals and non-goals

What success looks like, and what this deliberately does not attempt.

## Requirements

What the product must do, each testable.

## Open questions

What is still unresolved.
",
    revision_log!()
);

const MILESTONE_TEMPLATE: &str = concat!(
    "---
Stable-Id: assigned by `urzua new`; never written by hand
Status: Planned | InProgress | Done | WontDo
Date: YYYY-MM-DD
Author: name
---
# NNNN — Title

## What

What this milestone delivers, in one or two sentences. Concrete, not aspirational.

## Why

Why it is worth doing, and why now: the incident, conversation or finding that surfaced it.

## Done means

- One criterion a reviewer can verify in the repository: name the observable result, not a
  restatement of the What.
",
    revision_log!()
);

const SKILL_TEMPLATE: &str = "---
name: kebab-case-name, the folder's name
description: what the skill does and when to use it
---
# Title

What the skill does, step by step. Link each file kept beside this one, such as
`scripts/run.py`, so it is a referenced attachment.
";

const COMMAND_TEMPLATE: &str = "---
name: kebab-case-name, the file's name
description: what the command does
---
# Title

What the command does, step by step.
";

impl Profile {
    fn prefix(&self) -> String {
        self.id_prefix
            .map_or_else(|| self.name.to_ascii_uppercase(), str::to_string)
    }

    fn template_has_log(&self) -> bool {
        let log = urzua_core::config::RevisionLogId::default();
        self.template.lines().any(|line| log.opens_at(line))
    }
}

fn profile(name: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.name == name)
}

fn available() -> String {
    PROFILES
        .iter()
        .map(|p| p.name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The profiles named by `--types`, in the order given. An unknown name or one
/// listed twice is refused: a declared input that selects nothing is reported.
fn select_profiles(types: &[String]) -> Result<Vec<&'static Profile>, String> {
    let mut chosen: Vec<&'static Profile> = Vec::new();
    for raw in types {
        let name = raw.trim();
        let Some(found) = profile(name) else {
            return Err(format!(
                "unknown record type '{name}' in --types; the built-in profiles are: {}",
                available()
            ));
        };
        if chosen.iter().any(|p| p.name == found.name) {
            return Err(format!("record type '{name}' is listed twice in --types"));
        }
        chosen.push(found);
    }
    if chosen.is_empty() {
        return Err(format!(
            "--types names no record type; the built-in profiles are: {}",
            available()
        ));
    }
    Ok(chosen)
}

/// The layout root from `--dir`: relative, inside the repository, not hidden.
fn layout_root(dir: Option<&Path>) -> Result<PathBuf, String> {
    use std::path::Component;
    let dir = dir.unwrap_or_else(|| Path::new(DEFAULT_ROOT));
    let mut root = PathBuf::new();
    for component in dir.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) if !part.to_string_lossy().starts_with('.') => {
                root.push(part)
            }
            _ => {
                return Err(format!(
                    "--dir {} must be a relative path inside the repository with no `..` and no hidden component",
                    dir.display()
                ))
            }
        }
    }
    Ok(root)
}

fn strings(items: &[&str]) -> Value {
    Value::Sequence(items.iter().map(|s| Value::from(*s)).collect())
}

fn statuses_mapping(p: &Profile) -> Mapping {
    let mut m = Mapping::new();
    m.insert("values".into(), strings(p.values));
    m.insert("success".into(), strings(p.success));
    if !p.failure.is_empty() {
        m.insert("failure".into(), strings(p.failure));
    }
    if let Some(status) = p.structure.superseded {
        m.insert("superseded".into(), status.into());
    }
    m.insert("implementable".into(), strings(p.implementable));
    let initial = if p.structure.initial.is_empty() {
        &p.values[..1]
    } else {
        p.structure.initial
    };
    m.insert("initial".into(), strings(initial));
    if !p.structure.progress.is_empty() {
        m.insert("progress".into(), strings(p.structure.progress));
    }
    let mut transitions = Mapping::new();
    for (from, to) in p.transitions {
        transitions.insert(Value::from(*from), strings(to));
    }
    m.insert("transitions".into(), Value::Mapping(transitions));
    m
}

/// The revision log a type keeps, and for a versioned one the version it
/// starts at.
fn revision_log_mapping(versioned: bool) -> Mapping {
    let mut log = Mapping::new();
    log.insert("marker".into(), "**Revision log**".into());
    log.insert("required".into(), Value::Bool(true));
    log.insert("classes".into(), strings(&["substantive", "structural"]));
    log.insert("class_column".into(), "Class".into());
    log.insert("date_column".into(), "Date".into());
    log.insert("tool_class".into(), "structural".into());
    if versioned {
        let mut bump = Mapping::new();
        bump.insert("field".into(), "Version".into());
        bump.insert("classes".into(), strings(&["substantive", "structural"]));
        bump.insert("initial".into(), "0.1".into());
        log.insert("version_bump".into(), Value::Mapping(bump));
    }
    log
}

fn sections_mapping(s: &Structure) -> Mapping {
    let mut m = Mapping::new();
    m.insert("from".into(), "headings".into());
    m.insert("depth".into(), Value::from(2u64));
    m.insert("unique_headings".into(), Value::Bool(true));
    m.insert("no_skipped_levels".into(), Value::Bool(true));
    let required: Vec<Value> = s
        .required_sections
        .iter()
        .map(|name| {
            let mut one = Mapping::new();
            one.insert("name".into(), (*name).into());
            Value::Mapping(one)
        })
        .collect();
    m.insert("required".into(), Value::Sequence(required));
    m
}

fn type_mapping(p: &Profile, dir: &Path) -> Mapping {
    let mut entry = Mapping::new();
    entry.insert("dir".into(), dir.to_string_lossy().as_ref().into());
    entry.insert("prefix".into(), p.prefix().into());
    let status = urzua_core::config::RelationRole::Status.default_field_name();
    let required: Vec<&str> = std::iter::once(status)
        .filter(|_| !p.values.is_empty())
        .chain(p.required_fields.iter().copied())
        .collect();
    entry.insert("required_fields".into(), strings(&required));
    if let Some(file) = p.folder_entry {
        entry.insert("layout".into(), "folder".into());
        entry.insert("entry".into(), file.into());
        // The `.gitkeep` that keeps the empty directory in a clone is no record.
        entry.insert("exclude_files".into(), strings(&[".gitkeep"]));
    }
    if p.name_ids {
        let mut identity = Mapping::new();
        identity.insert("from".into(), "name".into());
        if p.name_field {
            identity.insert("field".into(), "name".into());
        }
        entry.insert("identity".into(), Value::Mapping(identity));
    }
    entry.insert("header_shape".into(), "yaml-frontmatter".into());
    // Declared, even empty, so a field a record adds beyond the required ones is
    // a finding and not an unchecked default (`config.known-fields-declaration-missing`).
    entry.insert("known_fields".into(), strings(p.known_fields));
    if !p.values.is_empty() {
        let mut relation = Mapping::new();
        relation.insert("date".into(), "Date".into());
        relation.insert("author".into(), "Author".into());
        if let Some(title) = p.title_field {
            relation.insert("title".into(), title.into());
        }
        if p.structure.superseded.is_some() {
            relation.insert("supersession".into(), SUPERSESSION.0.into());
        }
        entry.insert("relation_fields".into(), Value::Mapping(relation));
        entry.insert("statuses".into(), Value::Mapping(statuses_mapping(p)));
    }
    if !p.formats.is_empty() {
        let mut formats = Mapping::new();
        for f in p.formats {
            let mut one = Mapping::new();
            if let Some(pattern) = f.pattern {
                one.insert("pattern".into(), pattern.into());
            }
            if let Some(forbid) = f.forbid_pattern {
                one.insert("forbid_pattern".into(), forbid.into());
            }
            if let Some(max) = f.max_length {
                one.insert("max_length".into(), Value::from(max));
            }
            formats.insert(f.field.into(), Value::Mapping(one));
        }
        entry.insert("field_formats".into(), Value::Mapping(formats));
    }
    if p.versioned || p.structure.revision_log {
        entry.insert(
            "revision_log".into(),
            Value::Mapping(revision_log_mapping(p.versioned)),
        );
    } else if !p.template_has_log() {
        // The engine's default needs a log, which a new record of this type lacks.
        let mut log = Mapping::new();
        log.insert("required".into(), Value::Bool(false));
        entry.insert("revision_log".into(), Value::Mapping(log));
    }
    if !p.structure.required_sections.is_empty() {
        entry.insert(
            "sections".into(),
            Value::Mapping(sections_mapping(&p.structure)),
        );
    }
    if p.structure.declares_relations() {
        entry.insert("pointer_fields".into(), strings(p.structure.pointer_fields));
        entry.insert(
            "narrative_fields".into(),
            strings(p.structure.narrative_fields),
        );
    }
    entry
}

/// Each selected type with the directory it is laid out in.
fn layouts(profiles: &[&'static Profile], root: &Path) -> Vec<(&'static Profile, PathBuf)> {
    profiles.iter().map(|p| (*p, root.join(p.name))).collect()
}

fn render(
    profiles: &[&'static Profile],
    layouts: &[(&'static Profile, PathBuf)],
    proposed: &[ProposedRecordType],
) -> String {
    let mut types = Mapping::new();
    for (p, dir) in layouts {
        types.insert(Value::from(p.name), Value::Mapping(type_mapping(p, dir)));
    }
    // The profiles write the declarations in `declared`, so the rules that read
    // them have something to examine and are proposed; the rest stay withheld.
    let mut rules = proposed_rules_mapping(proposed, &declared(profiles));
    for (rule, _) in OWN_OUTPUT_FINDINGS {
        rules.remove(*rule);
    }
    let replaceable: Vec<&str> = profiles
        .iter()
        .filter(|p| p.structure.superseded.is_some())
        .map(|p| p.name)
        .collect();
    if !replaceable.is_empty() {
        rules.insert(
            Value::from(urzua_core::rules::RULE_RELATION_SUPERSESSION_STATUS),
            Value::from("error"),
        );
        rules.insert(
            Value::from(urzua_core::rules::RULE_RELATION_CROSS_TYPE_DISALLOWED),
            Value::from("warn"),
        );
    }
    let sequencing = profiles.iter().find_map(|p| p.structure.sequencing);
    if sequencing.is_some() {
        for rule in SEQUENCE_RULES {
            rules.insert(Value::from(*rule), Value::from("warn"));
        }
    }
    let mut config = assemble_config(
        "# Generated by `urzua init --types` (greenfield mode). Each type below is a built-in\n# profile written out in full: edit any line.",
        types,
        rules,
    );
    if !replaceable.is_empty() || sequencing.is_some() {
        config.push_str("\nrelation_pairs:\n");
    }
    if !replaceable.is_empty() {
        config.push_str(&supersession_pair(&replaceable));
    }
    if let Some((forward, inverse)) = sequencing {
        config.push_str(&sequencing_config(forward, inverse));
    }
    config
}

const SEQUENCE_RULES: &[&str] = &[
    urzua_core::rules::RULE_SEQUENCE_CYCLE,
    urzua_core::rules::RULE_SEQUENCE_UNRESOLVED_BLOCKER,
    urzua_core::rules::RULE_SEQUENCE_STATUS_AGREEMENT,
];

/// The `relation_pairs` entry the types a record can replace another in share.
/// Each links records of its own type; `cross_type: true` lets one replace
/// another's.
fn supersession_pair(types: &[&str]) -> String {
    let (forward, inverse) = SUPERSESSION;
    format!(
        "  - name: supersession\n    forward: {forward}\n    inverse: {inverse}\n    reciprocity: required\n    cross_type: false\n    types: [{}]\n",
        types.join(", ")
    )
}

/// The `relation_pairs` entry and the `roadmap` key a type with a dependency relation
/// needs, so the `sequence.*` rules have a pair to read.
fn sequencing_config(forward: &str, inverse: &str) -> String {
    format!(
        "  - name: sequencing\n    forward: {forward}\n    inverse: {inverse}\n    reciprocity: none\n    cross_type: true\n    acyclic: true\nroadmap:\n  pairs:\n    - sequencing\n"
    )
}

/// The declarations a selection of profiles writes: every profile writes its
/// fields and its status values and transitions, and a versioned one (`spec`)
/// also its revision log and the version it bumps (`BUG-73`).
pub(crate) fn declared(profiles: &[&Profile]) -> Vec<urzua_core::rules::Declaration> {
    use urzua_core::rules::Declaration;
    let mut declared = vec![
        Declaration::RequiredFields,
        Declaration::KnownFields,
        Declaration::DeclaredFields,
    ];
    if profiles.iter().any(|p| !p.values.is_empty()) {
        declared.push(Declaration::StatusValues);
        declared.push(Declaration::StatusTransitions);
    }
    if profiles.iter().any(|p| !p.structure.progress.is_empty()) {
        declared.push(Declaration::BlockedOrProgress);
    }
    if profiles.iter().any(|p| p.structure.superseded.is_some()) {
        declared.push(Declaration::SupersessionField);
        declared.push(Declaration::SupersededStatus);
    }
    if profiles.iter().any(|p| !p.formats.is_empty()) {
        declared.push(Declaration::FieldFormats);
    }
    if profiles
        .iter()
        .any(|p| p.versioned || p.structure.revision_log)
    {
        declared.push(Declaration::RevisionLog);
    }
    if profiles.iter().any(|p| p.versioned) {
        declared.push(Declaration::VersionBump);
    }
    if profiles.iter().any(|p| p.structure.declares_relations()) {
        declared.push(Declaration::PointerFields);
        declared.push(Declaration::PointerOrNarrativeFields);
    }
    if profiles
        .iter()
        .any(|p| !p.structure.required_sections.is_empty())
    {
        declared.push(Declaration::SectionsRequired);
        declared.push(Declaration::UniqueHeadings);
        declared.push(Declaration::NoSkippedLevels);
    }
    declared
}

/// The rules greenfield does not propose because they report on greenfield's own
/// output, with why: a configuration `check` then passes on the repository it was
/// written for. Each is named in the `rule-applicability` notice.
const OWN_OUTPUT_FINDINGS: &[(&str, &str)] = &[(
    urzua_core::rules::RULE_TYPE_NO_DECLARED_SPEC,
    "it asks each type for a `spec` pointer to a spec record, and a repository with no records has none yet; add `spec: SPEC-N` under a type once its spec exists",
)];

fn own_output_notice() -> Notice {
    let clauses: Vec<String> = OWN_OUTPUT_FINDINGS
        .iter()
        .map(|(rule, why)| format!("{rule} ({why})"))
        .collect();
    Notice::new(
        NoticeSeverity::Info,
        crate::NOTICE_RULE_APPLICABILITY.to_string(),
        format!(
            "not proposed, because each would report on this configuration as written: {}; enable it once that exists",
            clauses.join("; ")
        ),
    )
}

fn proposed_for(
    layouts: &[(&'static Profile, PathBuf)],
    discovered: &[PathBuf],
) -> Vec<ProposedRecordType> {
    layouts
        .iter()
        .map(|(p, dir)| ProposedRecordType {
            name: p.name.to_string(),
            dir: dir.to_string_lossy().to_string(),
            record_count: discovered
                .iter()
                .filter(|rel| {
                    rel.parent() == Some(dir.as_path())
                        && rel
                            .file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(is_record_shaped)
                })
                .count(),
            prefix: Some(p.prefix()),
            header_shape: HeaderShape::YamlFrontmatter,
            exclude_files: Vec::new(),
            required_sections: Vec::new(),
            notes: Vec::new(),
        })
        .collect()
}

const LISTED_PATHS: usize = 20;

/// Record-shaped files no selected type governs, named by path: reported, never
/// an error (SPEC-5). A hidden directory is never mentioned.
fn unclassified_notice(discovered: &[PathBuf], covered: &[PathBuf]) -> Option<Notice> {
    let mut paths: Vec<String> = discovered
        .iter()
        .filter(|rel| {
            rel.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(is_record_shaped)
                && !is_hidden_path(rel)
                && !covered.iter().any(|dir| rel.starts_with(dir))
        })
        .map(|rel| rel.to_string_lossy().to_string())
        .collect();
    if paths.is_empty() {
        return None;
    }
    let more = paths.len().saturating_sub(LISTED_PATHS);
    let total = paths.len();
    paths.truncate(LISTED_PATHS);
    let tail = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    Some(Notice::new(
        NoticeSeverity::Warning,
        NOTICE_INIT_SCAN.to_string(),
        format!(
            "not classified, because they are outside every selected type's directory: {total} record-shaped file(s): {}{tail}; they are governed by nothing until a type is declared for their directory",
            paths.join(", ")
        ),
    ))
}

/// What happened to one starter template.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct TemplateOutcome {
    #[serde(rename = "type")]
    record_type: String,
    path: PathBuf,
    /// `written`, `kept` (one already exists and is never overwritten) or
    /// `would-write` (a dry run).
    state: &'static str,
}

fn write_templates(
    repo_root: &Path,
    writer: Writer<'_>,
    profiles: &[&'static Profile],
    dry_run: bool,
) -> Result<Vec<TemplateOutcome>, String> {
    let mut out = Vec::new();
    for p in profiles {
        let rel = template_path(p);
        let full = repo_root.join(&rel);
        let state = if full.exists() {
            "kept"
        } else if dry_run {
            "would-write"
        } else {
            writer
                .check(&rel)?
                .replace(p.template)
                .map_err(|e| format!("could not write {}: {e}", full.display()))?;
            "written"
        };
        out.push(TemplateOutcome {
            record_type: p.name.to_string(),
            path: rel,
            state,
        });
    }
    Ok(out)
}

/// What happened to one selected type's record directory.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct DirectoryOutcome {
    #[serde(rename = "type")]
    record_type: String,
    path: PathBuf,
    /// `written` (created, with a `.gitkeep` so a clone has it), `kept` (it is
    /// already there) or `would-write` (a dry run).
    state: &'static str,
}

/// Creates each selected type's directory with a `.gitkeep`, so the declared
/// directory exists in a fresh clone and `doctor` and `check` see the type as
/// declared and not yet used, never as a misdeclared path (`BUG-73`'s class: a
/// config `init` writes must hold on the repository it was written for). An
/// existing directory is never touched.
fn write_directories(
    repo_root: &Path,
    writer: Writer<'_>,
    layouts: &[(&'static Profile, PathBuf)],
    dry_run: bool,
) -> Result<Vec<DirectoryOutcome>, String> {
    let mut out = Vec::new();
    for (p, rel) in layouts {
        let full = repo_root.join(rel);
        let state = if full.is_dir() {
            "kept"
        } else if dry_run {
            "would-write"
        } else {
            let keep = rel.join(".gitkeep");
            writer
                .check(&keep)?
                .replace("")
                .map_err(|e| format!("could not write {}: {e}", keep.display()))?;
            "written"
        };
        out.push(DirectoryOutcome {
            record_type: p.name.to_string(),
            path: rel.clone(),
            state,
        });
    }
    Ok(out)
}

/// Judges every file the run writes before the first is written, so a gate on one
/// leaves none of them.
fn judge_all(
    ctx: &InitContext,
    profiles: &[&'static Profile],
    layouts: &[(&'static Profile, PathBuf)],
) -> Result<(), String> {
    let writer = ctx.writer();
    let templates = profiles.iter().map(|p| template_path(p));
    let keeps = layouts
        .iter()
        .filter(|(_, dir)| !ctx.repo_root.join(dir).is_dir())
        .map(|(_, dir)| dir.join(".gitkeep"));
    for rel in templates
        .filter(|rel| !ctx.repo_root.join(rel).exists())
        .chain(keeps)
    {
        writer.check(&rel)?;
    }
    writer.check_config(ctx.config_path).map(|_| ())
}

fn template_path(p: &Profile) -> PathBuf {
    PathBuf::from(".urzua/templates").join(format!("{}.md", p.name))
}

/// Greenfield mode. Writes the templates (never over an existing one), then the
/// config whole or not at all. An existing config is a no-op only when this
/// selection would write exactly it.
pub(crate) fn run(ctx: &InitContext, types: &[String], dir: Option<&Path>) -> ExitCode {
    let profiles = match select_profiles(types) {
        Ok(p) => p,
        Err(why) => return emit(&CouldNotRun::new(FailureKind::Usage, why)),
    };
    let root = match layout_root(dir) {
        Ok(r) => r,
        Err(why) => return emit(&CouldNotRun::new(FailureKind::Usage, why)),
    };
    let layouts = layouts(&profiles, &root);
    let proposed = proposed_for(&layouts, ctx.discovered);
    let rendered = render(&profiles, &layouts, &proposed);
    // The file written must load: greenfield output is the product's first
    // sixty seconds, and a config `check` refuses is the worst outcome.
    if let Err(e) = urzua_core::config::parse(&rendered) {
        return emit(&CouldNotRun::new(FailureKind::Internal, format!(
            "greenfield generated a config that does not load ({e}); this is a bug in `urzua init`, nothing was written"
        )));
    }

    let mut notices = Vec::new();
    notices.extend(unclassified_notice(
        ctx.discovered,
        &layouts.iter().map(|(_, d)| d.clone()).collect::<Vec<_>>(),
    ));
    notices.extend(withheld_rule_notices(&declared(&profiles)));
    notices.push(own_output_notice());

    let mut written = !ctx.dry_run;
    if ctx.config_exists {
        let existing = std::fs::read_to_string(ctx.config_path).unwrap_or_default();
        if ctx.dry_run {
            notices.push(Notice::new(NoticeSeverity::Info, NOTICE_INIT_SCAN.to_string(), format!(
                "{} already exists; this dry run shows what greenfield would write and nothing was written",
                ctx.config_path.display()
            )));
        } else if existing == rendered {
            notices.push(Notice::new(
                NoticeSeverity::Info,
                NOTICE_INIT_SCAN.to_string(),
                format!(
                    "{} already holds exactly this configuration; nothing to change",
                    ctx.config_path.display()
                ),
            ));
            written = false;
        } else {
            return emit(&CouldNotRun::new(FailureKind::Environment, format!(
                "{} already exists and differs from what --types would write -- refusing to overwrite. Edit it directly, or remove it to re-run init.",
                ctx.config_path.display()
            )));
        }
    }

    if written {
        if let Err(why) = judge_all(ctx, &profiles, &layouts) {
            return emit(&CouldNotRun::new(FailureKind::Environment, why));
        }
    }
    let templates = match write_templates(ctx.repo_root, ctx.writer(), &profiles, ctx.dry_run) {
        Ok(t) => t,
        Err(why) => return emit(&CouldNotRun::new(FailureKind::Environment, why)),
    };
    let directories = match write_directories(ctx.repo_root, ctx.writer(), &layouts, ctx.dry_run) {
        Ok(d) => d,
        Err(why) => return emit(&CouldNotRun::new(FailureKind::Environment, why)),
    };
    if written {
        if let Err(why) =
            crate::commands::init::write_config(ctx.writer(), ctx.config_path, &rendered)
        {
            return emit(&CouldNotRun::new(FailureKind::Environment, why));
        }
    }
    emit(&InitReport {
        status: ReportStatus::Ok,
        dry_run: ctx.dry_run,
        config_path: ctx.relative_config_path(),
        proposed,
        written,
        config_yaml: ctx.dry_run.then_some(rendered),
        templates,
        directories,
        notices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_profile_loads_and_starts_in_its_first_status() {
        let profiles: Vec<&Profile> = PROFILES.iter().collect();
        let layouts = layouts(&profiles, Path::new("docs"));
        let proposed = proposed_for(&layouts, &[]);
        let config = urzua_core::config::parse(&render(&profiles, &layouts, &proposed)).unwrap();
        for p in PROFILES {
            let ty = config.record_types.get(p.name).unwrap();
            let Some(first) = p.values.first() else {
                assert!(ty.status_decl().is_none(), "{}", p.name);
                continue;
            };
            let decl = ty.status_decl().unwrap();
            assert_eq!(decl.values.first().map(String::as_str), Some(*first));
            assert!(p.required_fields.contains(&"Stable-Id"), "{}", p.name);
        }
    }

    #[test]
    fn a_layout_root_cannot_escape_or_hide() {
        assert!(layout_root(Some(Path::new("../x"))).is_err());
        assert!(layout_root(Some(Path::new("/x"))).is_err());
        assert!(layout_root(Some(Path::new("docs/.x"))).is_err());
        assert_eq!(
            layout_root(Some(Path::new("./a/b/"))).unwrap(),
            Path::new("a/b")
        );
        assert_eq!(layout_root(None).unwrap(), Path::new("docs"));
    }
}
