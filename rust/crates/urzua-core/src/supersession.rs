//! What a supersession is, read from the records and the configuration
//! (`ADR-117`): which fields link a replacement to the record it replaces,
//! which side is the old one, who was accepted, and whether a record's status
//! agrees with its links. Every reader asks this module, so a command that
//! completes a supersession and the rule that reports one cannot disagree.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use crate::config::{Config, RecordTypeConfig, RelationPair, RelationRole};
use crate::pointer_targets::PointerTargets;
use crate::record::Record;
use crate::rules::{extract_references, record_id, RecordIndex};
use crate::status_model::StatusDecl;
use crate::values::{FieldName, RecordId};

/// The supersession link fields of a record type.
#[derive(Debug, Clone, Copy)]
pub enum LinkFields<'a> {
    /// The type's supersession role field is one it does not declare.
    Undeclared,
    /// One field for both directions: it does not say which side is old.
    TwoWay(&'a str),
    /// The role field is a side of a relation pair the type carries. The
    /// pair's `forward` field runs from the replacement to what it replaced.
    Paired(&'a RelationPair),
}

pub fn link_fields<'a>(config: &'a Config, record_type: &str) -> LinkFields<'a> {
    let Some(rt) = config.record_types.get(record_type) else {
        return LinkFields::Undeclared;
    };
    let field = rt.relation_field(RelationRole::Supersession);
    if !declares(rt, field) {
        return LinkFields::Undeclared;
    }
    config
        .relation_pairs
        .iter()
        .find(|p| (p.forward == field || p.inverse == field) && carries(p, record_type))
        .map_or(LinkFields::TwoWay(field), LinkFields::Paired)
}

fn declares(rt: &RecordTypeConfig, field: &str) -> bool {
    rt.declared_fields().contains(&FieldName::new(field))
}

fn carries(pair: &RelationPair, record_type: &str) -> bool {
    pair.types
        .as_ref()
        .is_none_or(|types| types.iter().any(|t| t == record_type))
}

/// The relation pair `record_type` links supersessions with, when the type also
/// declares the status that means replaced (`statuses.superseded`).
pub fn judged_pair<'a>(config: &'a Config, record_type: &str) -> Option<&'a RelationPair> {
    config
        .record_types
        .get(record_type)?
        .status_decl()?
        .superseded?;
    match link_fields(config, record_type) {
        LinkFields::Paired(pair) => Some(pair),
        LinkFields::TwoWay(_) | LinkFields::Undeclared => None,
    }
}

/// A linked record's part in the supersession, seen from the other record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Replacement,
    Replaced,
    /// Linked by a two-way field only, which does not say.
    Either,
}

#[derive(Debug, Clone, Copy)]
pub struct Link<'a> {
    pub other: &'a Record,
    pub part: Part,
}

/// Where a record stands, by its own type's declared statuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// At the type's `statuses.superseded`.
    Superseded,
    /// At one of the type's `success` statuses.
    Accepted,
    /// At a status the declared transitions reach from a `success` one.
    OnceAccepted,
    /// At any other declared status: a proposal, or a rejected one.
    NeverAccepted,
    /// The header, the status or the declaration does not say.
    Unknown,
}

/// [`Standing`] of one record, read from its own header alone.
pub fn standing_of(config: &Config, record: &Record) -> Standing {
    config
        .record_types
        .get(&record.record_type)
        .map_or(Standing::Unknown, |rt| {
            TypeFacts::of(config, &record.record_type, rt).standing(record)
        })
}

/// Whether a record's status and its supersession links agree.
#[derive(Debug, Clone)]
pub enum Agreement<'a> {
    /// The type declares no superseded status, or the status cannot be read.
    NotJudged,
    Agrees,
    /// Accepted, and these accepted or superseded records replaced it.
    StatusNotMoved(Vec<&'a Record>),
    /// Accepted, linked by a two-way field to these accepted records.
    BothAccepted(Vec<&'a Record>),
    /// Superseded, and no link leads to a record that was accepted. Holds the
    /// records its links name as a possible replacement.
    NoReplacement(Vec<&'a Record>),
}

struct TypeFacts<'a> {
    fields: LinkFields<'a>,
    status_field: &'a str,
    decl: Option<StatusDecl>,
    once_accepted: BTreeSet<String>,
}

impl Part {
    fn seen_back(self) -> Part {
        match self {
            Part::Replacement => Part::Replaced,
            Part::Replaced => Part::Replacement,
            Part::Either => Part::Either,
        }
    }
}

/// The supersession links of a corpus, resolved once.
pub struct Supersessions<'a> {
    config: &'a Config,
    types: HashMap<&'a str, TypeFacts<'a>>,
    targets: PointerTargets,
    links: HashMap<&'a Path, Vec<Link<'a>>>,
}

impl<'a> Supersessions<'a> {
    pub fn read(records: &'a [Record], config: &'a Config, index: &RecordIndex<'a>) -> Self {
        let mut read = Supersessions {
            config,
            types: config
                .record_types
                .iter()
                .map(|(name, rt)| (name.as_str(), TypeFacts::of(config, name, rt)))
                .collect(),
            targets: crate::pointer_targets::constraints(config),
            links: HashMap::new(),
        };
        for record in records {
            for (field, part) in read.fields_read(record) {
                for reference in extract_references(record.header.get(field).unwrap_or("")) {
                    let Some(other) = index.get(&RecordId::new(&reference)).copied() else {
                        continue;
                    };
                    if read.may_name(record, field, other) && other.path != record.path {
                        read.add(record, other, part);
                    }
                }
            }
        }
        read
    }

    /// The link fields `record`'s type declares, each with the part a record
    /// named in it plays.
    fn fields_read(&self, record: &Record) -> Vec<(&'a str, Part)> {
        let Some(facts) = self.types.get(record.record_type.as_str()) else {
            return Vec::new();
        };
        match facts.fields {
            LinkFields::Undeclared => Vec::new(),
            LinkFields::TwoWay(field) => vec![(field, Part::Either)],
            LinkFields::Paired(pair) => [
                (pair.forward.as_str(), Part::Replaced),
                (pair.inverse.as_str(), Part::Replacement),
            ]
            .into_iter()
            .filter(|(field, _)| declares(&self.config.record_types[&record.record_type], field))
            .collect(),
        }
    }

    /// Whether the configuration lets `record`'s link field `field` name a record
    /// of `other`'s type. A pair that keeps to one type, or to listed types,
    /// links no other.
    pub fn may_name(&self, record: &Record, field: &str, other: &Record) -> bool {
        let paired = match self.fields(&record.record_type) {
            LinkFields::Paired(pair) => {
                (pair.cross_type || record.record_type == other.record_type)
                    && carries(pair, &other.record_type)
            }
            _ => true,
        };
        paired
            && crate::pointer_targets::allowed(&self.targets, &record.record_type, field)
                .is_none_or(|t| t.contains(&other.record_type))
    }

    /// Records a link on both ends. A field that states the direction settles
    /// a pair of records that a two-way field also links.
    fn add(&mut self, record: &'a Record, other: &'a Record, part: Part) {
        for (from, to, part) in [(record, other, part), (other, record, part.seen_back())] {
            let links = self.links.entry(from.path.as_path()).or_default();
            let same = |l: &Link<'_>| l.other.path == to.path;
            if part != Part::Either {
                links.retain(|l| !same(l) || l.part != Part::Either);
            }
            if !links
                .iter()
                .any(|l| same(l) && (l.part == part || part == Part::Either))
            {
                links.push(Link { other: to, part });
            }
        }
    }

    pub fn fields(&self, record_type: &str) -> LinkFields<'a> {
        self.types
            .get(record_type)
            .map_or(LinkFields::Undeclared, |t| t.fields)
    }

    /// The statuses `record`'s type declares.
    pub fn statuses(&self, record: &Record) -> Option<&StatusDecl> {
        self.types.get(record.record_type.as_str())?.decl.as_ref()
    }

    /// The status `record`'s type declares to mean replaced.
    pub fn superseded_status(&self, record: &Record) -> Option<&str> {
        self.statuses(record)?.superseded.as_deref()
    }

    /// Whether `record`, never accepted, can no longer be: it is at a `failure`
    /// status, or no declared transition leads from its status to a `success` one.
    pub fn was_rejected(&self, record: &Record) -> bool {
        let Some(facts) = self.types.get(record.record_type.as_str()) else {
            return false;
        };
        let (Some(decl), Some(status)) = (&facts.decl, record.header.get(facts.status_field))
        else {
            return false;
        };
        facts.standing(record) == Standing::NeverAccepted
            && (decl.failure.iter().any(|s| s == status)
                || decl.has_transitions()
                    && !reached(decl, [status]).iter().any(|s| decl.is_success(s)))
    }

    /// Whether the links that state a direction say `later` was itself replaced,
    /// directly or through others, by `earlier`.
    pub fn was_replaced_by(&self, later: &'a Record, earlier: &Record) -> bool {
        let mut seen: BTreeSet<&Path> = BTreeSet::new();
        let mut next = vec![later];
        while let Some(record) = next.pop() {
            for link in self.links(record) {
                if link.part != Part::Replacement || !seen.insert(link.other.path.as_path()) {
                    continue;
                }
                if link.other.path == earlier.path {
                    return true;
                }
                next.push(link.other);
            }
        }
        false
    }

    /// Whether the superseded `record` has a replacement of its own: with `moved`,
    /// as it would once that record reads superseded.
    pub fn has_a_replacement(&self, record: &'a Record, moved: Option<&Record>) -> bool {
        self.leads_to_a_replacement(record, moved) != Some(false)
    }

    /// Whether `target` names `claimant` back, in a field that agrees with the
    /// claim that `target` plays `part`.
    pub fn names_back(&self, target: &Record, claimant: &RecordId, part: Part) -> bool {
        self.fields_read(target).into_iter().any(|(field, plays)| {
            (plays == part.seen_back() || plays == Part::Either || part == Part::Either)
                && extract_references(target.header.get(field).unwrap_or(""))
                    .iter()
                    .any(|r| RecordId::new(r) == *claimant)
        })
    }

    /// Whether either record's type declares the status that means replaced, so
    /// a link between the two is read by direction (`ADR-117`).
    pub fn either_declares(&self, record: &Record, other: &Record) -> bool {
        self.superseded_status(record).is_some() || self.superseded_status(other).is_some()
    }

    /// The part a record named in `field` of `record`'s type plays.
    pub fn part_named_in(&self, record: &Record, field: &str) -> Part {
        self.fields_read(record)
            .into_iter()
            .find(|(f, _)| *f == field)
            .map_or(Part::Either, |(_, part)| part)
    }

    /// The field `target` names a claimant back in, when the claim says
    /// `target` plays `part`. `None` when only one direction could be written
    /// and the claim does not say which.
    pub fn echo_field(&self, target: &Record, part: Part) -> Option<&'a str> {
        match (self.fields(&target.record_type), part) {
            (LinkFields::TwoWay(field), _) => Some(field),
            (LinkFields::Paired(pair), Part::Replaced) => Some(&pair.inverse),
            (LinkFields::Paired(pair), Part::Replacement) => Some(&pair.forward),
            (LinkFields::Paired(_), Part::Either) | (LinkFields::Undeclared, _) => None,
        }
    }

    /// Whether the declared transitions let `record` move from its status to
    /// the superseded one; a type with no lifecycle forbids no move.
    pub fn may_be_superseded(&self, record: &Record) -> bool {
        let Some(facts) = self.types.get(record.record_type.as_str()) else {
            return false;
        };
        let Some(decl) = &facts.decl else {
            return false;
        };
        match (&decl.superseded, record.header.get(facts.status_field)) {
            (Some(to), Some(from)) => !decl.has_transitions() || decl.allows(from, to),
            _ => false,
        }
    }

    pub fn links(&self, record: &Record) -> &[Link<'a>] {
        self.links
            .get(record.path.as_path())
            .map_or(&[], Vec::as_slice)
    }

    pub fn standing(&self, record: &Record) -> Standing {
        self.types
            .get(record.record_type.as_str())
            .map_or(Standing::Unknown, |t| t.standing(record))
    }

    /// Whether `record` is a proposal, or was rejected, in a type that declares
    /// a superseded status: its claim to replace another binds nothing.
    pub fn claims_as_a_proposal(&self, record: &Record) -> bool {
        self.superseded_status(record).is_some() && self.standing(record) == Standing::NeverAccepted
    }

    pub fn agreement(&self, record: &Record) -> Agreement<'a> {
        if self.superseded_status(record).is_none() {
            return Agreement::NotJudged;
        }
        match self.standing(record) {
            Standing::Accepted => self.accepted_agreement(record),
            Standing::Superseded => match self.leads_to_a_replacement(record, None) {
                Some(false) => Agreement::NoReplacement(self.possible_replacements(record)),
                Some(true) => Agreement::Agrees,
                None => Agreement::NotJudged,
            },
            Standing::OnceAccepted | Standing::NeverAccepted => Agreement::Agrees,
            Standing::Unknown => Agreement::NotJudged,
        }
    }

    fn accepted_agreement(&self, record: &Record) -> Agreement<'a> {
        let linked = |part: Part, stands: &dyn Fn(&'a Record) -> bool| -> Vec<&'a Record> {
            self.links(record)
                .iter()
                .filter(|l| l.part == part && stands(l.other))
                .map(|l| l.other)
                .collect()
        };
        let replaced_by = linked(Part::Replacement, &|r| {
            matches!(self.standing(r), Standing::Accepted | Standing::Superseded)
        });
        if !replaced_by.is_empty() {
            return Agreement::StatusNotMoved(replaced_by);
        }
        // Where only one of the two types declares the status, the old record may
        // be the one that has none to move to.
        let both = linked(Part::Either, &|r| {
            self.standing(r) == Standing::Accepted && self.superseded_status(r).is_some()
        });
        if both.is_empty() {
            Agreement::Agrees
        } else {
            Agreement::BothAccepted(both)
        }
    }

    fn possible_replacements(&self, record: &Record) -> Vec<&'a Record> {
        self.links(record)
            .iter()
            .filter(|l| l.part != Part::Replaced)
            .map(|l| l.other)
            .collect()
    }

    /// Follows the links from a superseded record, through superseded ones, to
    /// a record that was accepted and still stands on its own. `None` when none
    /// is found and some linked record's standing cannot be read. `moved` is
    /// read as superseded whatever its status says.
    fn leads_to_a_replacement(&self, record: &Record, moved: Option<&Record>) -> Option<bool> {
        let mut seen: BTreeSet<&Path> = [record.path.as_path()].into();
        let mut next = self.possible_replacements(record);
        let mut unknown = false;
        while let Some(candidate) = next.pop() {
            if !seen.insert(candidate.path.as_path()) {
                continue;
            }
            let standing = if moved.is_some_and(|m| m.path == candidate.path) {
                Standing::Superseded
            } else {
                self.standing(candidate)
            };
            match standing {
                Standing::Accepted | Standing::OnceAccepted => return Some(true),
                Standing::Superseded => next.extend(self.possible_replacements(candidate)),
                Standing::NeverAccepted => {}
                Standing::Unknown => unknown = true,
            }
        }
        if unknown {
            None
        } else {
            Some(false)
        }
    }
}

impl<'a> TypeFacts<'a> {
    fn of(config: &'a Config, name: &str, rt: &'a RecordTypeConfig) -> Self {
        let decl = rt.status_decl();
        TypeFacts {
            fields: link_fields(config, name),
            status_field: rt.relation_field(RelationRole::Status),
            once_accepted: decl
                .as_ref()
                .map(|d| reached(d, d.success.iter().map(String::as_str)))
                .unwrap_or_default(),
            decl,
        }
    }

    fn standing(&self, record: &Record) -> Standing {
        let (Some(decl), Some(status)) = (&self.decl, record.header.get(self.status_field)) else {
            return Standing::Unknown;
        };
        if decl.superseded.as_deref() == Some(status) {
            Standing::Superseded
        } else if decl.is_success(status) {
            Standing::Accepted
        } else if self.once_accepted.contains(status) {
            Standing::OnceAccepted
        } else if decl.declares(status) && !decl.success.is_empty() {
            Standing::NeverAccepted
        } else {
            Standing::Unknown
        }
    }
}

/// The statuses the declared transitions reach from `from`.
fn reached<'s>(decl: &StatusDecl, from: impl IntoIterator<Item = &'s str>) -> BTreeSet<String> {
    let mut reached = BTreeSet::new();
    let mut next: Vec<String> = from.into_iter().map(str::to_string).collect();
    while let Some(status) = next.pop() {
        for to in decl.transitions.get(&status).into_iter().flatten() {
            if reached.insert(to.clone()) {
                next.push(to.clone());
            }
        }
    }
    reached
}

/// The records in the order a report names them: by number, then path. It says
/// nothing about which of two records replaced the other.
pub fn filing_order(record: &Record) -> (u64, &Path) {
    let number = record_id(record)
        .and_then(|id| id.rsplit('-').next().and_then(|n| n.parse().ok()))
        .unwrap_or(u64::MAX);
    (number, record.path.as_path())
}
