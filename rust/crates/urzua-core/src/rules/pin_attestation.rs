//! `diff.pin-changed-unattested`: in a record the base holds, every pin the
//! head carries is either unchanged at the same occurrence or accounted for by
//! rows the pinning tools write; and every pin a change adds or moves, in a new
//! record too, matches some version of its file.

use super::*;
use crate::fix::pin::Replaced;
use crate::placeholders::ATTEST_REASON;
use crate::report::{census_records, Outcome};

/// One evidence citation: where it sits (the evidence field, or a Done-means
/// item clause), the locator as `display()` shows it (path and scope) and the
/// hash its pin holds (`None` when unpinned), in evidence order.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pin {
    /// The Done-means item that cites it, from 1; `None` for the evidence field.
    item: Option<usize>,
    category: String,
    locator: String,
    hash: Option<String>,
}

fn pins_of(config: &Config, text: &str, item: Option<usize>, out: &mut Vec<Pin>) {
    for entry in crate::locator::realized_by_evidence(text, &config.embodiment) {
        let pin = match entry.parsed {
            Ok(l) => Pin {
                item,
                category: entry.category.clone(),
                locator: l.display(),
                hash: match &l.anchor {
                    Some(crate::locator::Anchor::Pin(h)) => Some(h.clone()),
                    _ => None,
                },
            },
            Err(_) => Pin {
                item,
                category: entry.category,
                locator: entry.raw,
                hash: None,
            },
        };
        out.push(pin);
    }
}

/// Every evidence citation of a record, field first, then the item clauses.
fn citations(config: &Config, record: &Record) -> Vec<Pin> {
    let field = relation_field_name(
        config,
        &record.record_type,
        crate::config::RelationRole::EmbodimentLocator,
    );
    let mut out = Vec::new();
    if let Some(v) = record.header.get(field) {
        pins_of(config, v, None, &mut out);
    }
    for item in record.items.iter().flat_map(|i| &i.items) {
        if let Some(clause) = item.evidence.as_ref().filter(|c| c.valid) {
            pins_of(config, &clause.text, Some(item.n), &mut out);
        }
    }
    out
}

/// One change of evidence a tool-written row attests.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    /// A pin moved from one of `from` to `to` (re-baseline, merge).
    Move {
        locator: String,
        from: Vec<String>,
        to: String,
    },
    /// A renewal that acknowledged drift of `locator` and lists it at `to`.
    Renewed { locator: String, to: String },
    /// A first pin; `category` is the tier its row names (`None` for a row
    /// written without one).
    First {
        category: Option<String>,
        locator: String,
        to: String,
    },
    Replace {
        from_category: Option<String>,
        to_category: Option<String>,
        replaced: Replaced,
    },
    Remove {
        category: Option<String>,
        locator: String,
        hash: String,
    },
}

/// The events of the rows the head's log gained since the base, each read by
/// the parser that sits beside its writer.
fn added_events(config: &Config, record: &Record, now: &str, then: &str) -> Vec<Event> {
    let (id, shape) = (
        config.revision_log_id(&record.record_type),
        config.revision_log_shape(&record.record_type),
    );
    let rows = |text: &str| -> Vec<String> {
        match find_revision_log_entries(text, &id, &shape) {
            Some(Ok(log)) => log.entries.into_iter().map(|e| e.row).collect(),
            _ => Vec::new(),
        }
    };
    let mut before = rows(then);
    let mut out = Vec::new();
    for row in rows(now) {
        if let Some(i) = before.iter().position(|r| *r == row) {
            before.swap_remove(i);
            continue;
        }
        out.extend(row_events(&row));
    }
    out
}

fn tiered(named: &str) -> (Option<String>, String) {
    let (tier, rest) = crate::locator::split_tier(named);
    (tier.map(str::to_string), rest.to_string())
}

fn row_events(row: &str) -> Vec<Event> {
    let moves = |pins: Vec<crate::fix::RowPin>| {
        pins.into_iter()
            .map(|p| Event::Move {
                locator: p.locator,
                from: p.from,
                to: p.to,
            })
            .collect()
    };
    if let Some(pins) = crate::fix::rebaseline_row_pins(row) {
        return moves(pins);
    }
    if let Some(pins) = crate::conflicts::merge_row_pins(row) {
        return moves(pins);
    }
    if let Some(r) = crate::fix::pin::parse_replaced_row(row) {
        let (from_category, from_locator) = tiered(&r.from_locator);
        let (to_category, to_locator) = tiered(&r.to_locator);
        return vec![Event::Replace {
            from_category,
            to_category,
            replaced: Replaced {
                from_locator,
                to_locator,
                ..r
            },
        }];
    }
    if let Some((named, hash)) = crate::fix::pin::parse_removed_row(row) {
        let (category, locator) = tiered(&named);
        return vec![Event::Remove {
            category,
            locator,
            hash,
        }];
    }
    if let Some(pins) = crate::reverify::parse_pinned_row(row) {
        return pins
            .into_iter()
            .map(|(named, to)| {
                let (category, locator) = tiered(&named);
                Event::First {
                    category,
                    locator,
                    to,
                }
            })
            .collect();
    }
    if let Some(renewed) = crate::reverify::parse_reverified_row(row) {
        let acknowledged = |l: &str| {
            renewed
                .acknowledged
                .iter()
                .any(|a| a.split_once(':').map_or(a.as_str(), |(_, rest)| rest) == l)
        };
        return renewed
            .pins
            .iter()
            .filter(|(l, _)| acknowledged(l))
            .map(|(locator, to)| Event::Renewed {
                locator: locator.clone(),
                to: to.clone(),
            })
            .collect();
    }
    Vec::new()
}

/// Whether two hash texts name the same hash: equal, or one is the
/// 12-character form the rows write of the other.
fn same(a: &str, b: &str) -> bool {
    a == b || (a.len() == 12 && b.starts_with(a)) || (b.len() == 12 && a.starts_with(b))
}

fn short(hash: &str) -> &str {
    hash.get(..12).unwrap_or(hash)
}

/// A pin as the rows follow it; `category` is `None` where a row named no tier.
#[derive(Debug, Clone)]
struct Node {
    category: Option<String>,
    locator: String,
    hash: String,
}

impl Node {
    fn of(pin: &Pin) -> Option<Node> {
        Some(Node {
            category: Some(pin.category.clone()),
            locator: pin.locator.clone(),
            hash: pin.hash.clone()?,
        })
    }

    fn is(&self, category: &Option<String>, locator: &str, hash: &str) -> bool {
        let tier = category.is_none() || self.category.is_none() || *category == self.category;
        tier && self.locator == locator && same(&self.hash, hash)
    }

    fn is_node(&self, other: &Node) -> bool {
        self.is(&other.category, &other.locator, &other.hash)
    }
}

/// Every pin the rows lead to from `reached`, those included: a re-pin or a
/// merge from a hash already reached, a renewal that acknowledged the locator's
/// drift, and a move to another locator. A branch may re-pin, move and re-pin
/// again, so each row can start where another ended.
fn reach(events: &[Event], mut reached: Vec<Node>) -> Vec<Node> {
    loop {
        let before = reached.len();
        for e in events {
            let next: Vec<Node> = reached.iter().filter_map(|n| step(e, n)).collect();
            for n in next {
                if !reached.iter().any(|r| r.is_node(&n)) {
                    reached.push(n);
                }
            }
        }
        if reached.len() == before {
            return reached;
        }
    }
}

/// Where the row of `event` takes the pin `at`, if it starts there.
fn step(event: &Event, at: &Node) -> Option<Node> {
    let to = |hash: &String| {
        Some(Node {
            hash: hash.clone(),
            ..at.clone()
        })
    };
    match event {
        Event::Move {
            locator,
            from,
            to: hash,
        } if *locator == at.locator && from.iter().any(|f| same(f, &at.hash)) => to(hash),
        Event::Renewed { locator, to: hash } if *locator == at.locator => to(hash),
        Event::Replace {
            from_category,
            to_category,
            replaced: r,
        } if at.is(from_category, &r.from_locator, &r.from_hash) => Some(Node {
            category: to_category.clone().or_else(|| at.category.clone()),
            locator: r.to_locator.clone(),
            hash: r.to_hash.clone(),
        }),
        _ => None,
    }
}

/// Whether the rows lead the base's pin to the head's, or remove the one and
/// pin the other.
fn changed_ok(events: &[Event], base: &[Pin], was: &Pin, is: &Pin) -> bool {
    let (Some(was_at), Some(is_at)) = (Node::of(was), Node::of(is)) else {
        return false;
    };
    reach(events, vec![was_at])
        .iter()
        .any(|n| n.is_node(&is_at))
        || (removed_ok(events, was) && added_ok(events, base, is))
}

/// A first pin, or the new side of a move of a pin the base held or a row
/// pinned, followed through any rows after it.
fn added_ok(events: &[Event], base: &[Pin], head: &Pin) -> bool {
    let first = || {
        events.iter().filter_map(|e| match e {
            Event::First {
                category,
                locator,
                to,
            } => Some(Node {
                category: category.clone(),
                locator: locator.clone(),
                hash: to.clone(),
            }),
            _ => None,
        })
    };
    let held = reach(
        events,
        base.iter().filter_map(Node::of).chain(first()).collect(),
    );
    let moved = events
        .iter()
        .filter(|e| matches!(e, Event::Replace { .. }))
        .flat_map(|e| held.iter().filter_map(|n| step(e, n)));
    let Some(head) = Node::of(head) else {
        return false;
    };
    reach(events, first().chain(moved).collect())
        .iter()
        .any(|n| n.is_node(&head))
}

/// A removal, or the old side of a move, of the base's pin or of what the rows
/// made of it.
fn removed_ok(events: &[Event], base: &Pin) -> bool {
    let held = reach(events, Node::of(base).into_iter().collect());
    events.iter().any(|e| match e {
        Event::Remove {
            category,
            locator,
            hash,
        } => held.iter().any(|n| n.is(category, locator, hash)),
        Event::Replace { .. } => held.iter().any(|n| step(e, n).is_some()),
        _ => false,
    })
}

/// One unaccounted change of evidence: the finding variant and what happened.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Problem {
    variant: &'static str,
    /// The pin the problem is on: the head's, or the base's for a removed one.
    pin: Pin,
    what: String,
}

/// Pairs head pins with base pins: first an unused base pin at the same kind
/// of site with the same locator and hash, then one with the same locator and
/// hash anywhere (an unchanged pin is unchanged wherever it sits). Returns the
/// pinned citations left unpaired on each side, by index.
fn unpaired(base: &[Pin], head: &[Pin]) -> (Vec<usize>, Vec<usize>) {
    let mut b_used: Vec<bool> = base.iter().map(|p| p.hash.is_none()).collect();
    let mut h_left = Vec::new();
    let mut h_rest: Vec<usize> = (0..head.len())
        .filter(|&i| head[i].hash.is_some())
        .collect();
    for same_site in [true, false] {
        let mut still = Vec::new();
        for i in h_rest {
            let h = &head[i];
            let found = (0..base.len()).find(|&j| {
                !b_used[j]
                    && base[j].category == h.category
                    && base[j].locator == h.locator
                    && base[j].hash == h.hash
                    && (!same_site || base[j].item.is_some() == h.item.is_some())
            });
            match found {
                Some(j) => b_used[j] = true,
                None => still.push(i),
            }
        }
        h_rest = still;
    }
    h_left.extend(h_rest);
    let b_left = (0..base.len()).filter(|&j| !b_used[j]).collect();
    (b_left, h_left)
}

/// Every pin the head carries that is neither unchanged nor accounted for, and
/// every base pin that went without a row. After pairing unchanged pins, the
/// pins left at one locator are compared in order: a base pin and a head pin
/// left at the same locator are a change (so a current hash copied over a stale
/// one is reported), a head pin left alone was added and a base pin left alone
/// was removed. Pins pair only within one tier. A base pin left alone that the
/// head still pins in the same tier at the same hash was a duplicate the head
/// collapsed (`collapsed`), so the evidence is unchanged. A citation added or
/// removed without a pin is not judged.
fn unattested(base: &[Pin], head: &[Pin], events: &[Event]) -> Vec<Problem> {
    let (b_left, h_left) = unpaired(base, head);
    let mut out = Vec::new();
    let mut b_pool: Vec<usize> = b_left;
    for i in h_left {
        let locator = &head[i].locator;
        let h = head[i].hash.as_deref().unwrap_or_default();
        match b_pool
            .iter()
            .position(|&j| base[j].category == head[i].category && base[j].locator == *locator)
        {
            Some(k) => {
                let j = b_pool.remove(k);
                let b = base[j].hash.as_deref().unwrap_or_default();
                if !changed_ok(events, base, &base[j], &head[i]) {
                    out.push(Problem {
                        variant: "pin-changed-unattested",
                        pin: head[i].clone(),
                        what: format!(
                            "the pin on '{locator}' changed from {} to {} with no row the pinning tools write for that change",
                            short(b),
                            short(h)
                        ),
                    });
                }
            }
            None => {
                if !added_ok(events, base, &head[i]) {
                    out.push(Problem {
                        variant: "pin-added-unattested",
                        pin: head[i].clone(),
                        what: format!(
                            "a pin on '{locator}' ({}) was added with no row the pinning tools write: a first pin, a new pinned locator, a changed scope and a pin moved to another file each need one",
                            short(h)
                        ),
                    });
                }
            }
        }
    }
    for j in b_pool {
        let locator = &base[j].locator;
        let b = base[j].hash.as_deref().unwrap_or_default();
        if removed_ok(events, &base[j]) || collapsed(base, head, j) {
            continue;
        }
        let what = if head.iter().any(|p| p.locator == *locator) {
            format!(
                "the pin on '{locator}' was removed (it was {}): un-pinning weakens the evidence",
                short(b)
            )
        } else {
            format!(
                "the pinned locator '{locator}' ({}) was removed with no row",
                short(b)
            )
        };
        out.push(Problem {
            variant: "pin-removed",
            pin: base[j].clone(),
            what,
        });
    }
    out
}

/// True when the head still pins base pin `j`'s tier, locator and hash and
/// left no more of its citations unpinned than the base did: a duplicate the
/// head collapsed, not a pin stripped from a citation it kept.
fn collapsed(base: &[Pin], head: &[Pin], j: usize) -> bool {
    let b = &base[j];
    let at = |p: &&Pin| p.category == b.category && p.locator == b.locator;
    let unpinned = |pins: &[Pin]| pins.iter().filter(at).filter(|p| p.hash.is_none()).count();
    head.iter().filter(at).any(|p| p.hash == b.hash) && unpinned(head) <= unpinned(base)
}

/// How every command in a message ends.
fn attested() -> String {
    format!("--actor agent --reason \"{ATTEST_REASON}\"` (`--actor human` when a person runs it)")
}

/// `fix --pin --add` for `pin`, which works on the record as it is on disk.
fn add_command(pin: &Pin, record: &str) -> String {
    let item = pin.item.map_or(String::new(), |n| format!(" --item {n}"));
    format!(
        "`urzua fix --pin --apply --ids {record} --add '{}:{}'{item} {}",
        pin.category,
        pin.locator,
        attested()
    )
}

/// The command that writes the row a problem lacks, for its message.
fn remedy(p: &Problem, record: &str) -> String {
    let (tail, locator) = (attested(), &p.pin.locator);
    match p.variant {
        "pin-changed-unattested" => format!(
            "put the merge base's pin back, then re-pin with `urzua fix --rebaseline --apply --ids {record} {tail}"
        ),
        "pin-added-unattested" => format!(
            "leave the hash to the tool: first run {}, which adds the locator to the record as it is on disk and pins it (where the record already holds it with a hand-typed `@sha256:`, take that off first); then, in a second edit, set a status that rests on it; to move a pin to another locator (a new scope, a renamed file), restore the old locator and run `urzua fix --pin --apply --ids {record} --replace '<old locator>=<new locator>' {tail}",
            add_command(&p.pin, record)
        ),
        _ => format!(
            "restore the pin; if the record no longer rests on it, run `urzua fix --pin --apply --ids {record} --remove '{locator}' {tail}, or `--replace '{locator}=<new locator>'` when other evidence carries the claim"
        ),
    }
}

/// A pin a change adds or moves, whose hash its file has to have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinToMatch {
    pub category: String,
    pub locator: crate::locator::Locator,
    pub hash: String,
}

/// One that no version read has, and what the locator hashes to now (`None`
/// where it resolves to nothing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmatchedPin {
    pub pin: PinToMatch,
    pub now: Option<String>,
}

/// What the caller found for the pins [`pins_to_match`] lists: reading files and
/// their history is its part.
#[derive(Debug, Clone, Default)]
pub struct PinVersions {
    pub unmatched: HashMap<PathBuf, Vec<UnmatchedPin>>,
    /// The records are an edit not written yet, so a pin has to match its file
    /// as it is now and no commit is read.
    pub proposed: bool,
    /// The merge base's copy of a proposed record, whose pins may be put back.
    pub merge_base: HashMap<PathBuf, String>,
}

fn parsed(config: &Config, record: &Record, text: &str) -> Record {
    let mut copy = Record::parse_declared(config, PathBuf::new(), &record.record_type, text);
    delivery_items::attach_done_items_to(&mut copy, config, text);
    copy
}

fn holds(pins: &[Pin], pin: &Pin) -> bool {
    pins.iter()
        .any(|p| p.category == pin.category && p.locator == pin.locator && p.hash == pin.hash)
}

/// The pins of `record` that none of the committed `copies` of it holds, each
/// once: what a change added or moved.
pub fn pins_to_match(config: &Config, record: &Record, copies: &[&str]) -> Vec<PinToMatch> {
    let held: Vec<Pin> = copies
        .iter()
        .flat_map(|text| citations(config, &parsed(config, record, text)))
        .collect();
    let mut seen: Vec<Pin> = Vec::new();
    for pin in citations(config, record) {
        if pin.hash.is_some() && !holds(&held, &pin) && !holds(&seen, &pin) {
            seen.push(pin);
        }
    }
    seen.into_iter()
        .filter_map(|p| {
            Some(PinToMatch {
                locator: crate::locator::parse_locator(&p.locator).ok()?,
                category: p.category,
                hash: p.hash?,
            })
        })
        .collect()
}

/// The message of a pin no version of its file has. It does not say the hash
/// was made up: a squash or a rebase loses the version a right one matched.
fn unmatched_message(u: &UnmatchedPin, pin: &Pin, record: &str, proposed: bool) -> String {
    let (locator, hash, tail) = (&pin.locator, short(&u.pin.hash), attested());
    let now = match &u.now {
        Some(h) => format!("it is {} now", short(h)),
        None => "it resolves to nothing now".to_string(),
    };
    if proposed {
        return format!(
            "the pin on '{locator}' ({hash}) does not match the file as it is, and {now}; leave the pin out of the edit and run {} on the record as it is on disk, or, for a pin the record already has, `urzua fix --rebaseline --apply --ids {record} {tail}",
            add_command(pin, record)
        );
    }
    let remedy = match &u.now {
        Some(_) => format!("read what the file holds now, then re-pin with `urzua fix --rebaseline --apply --ids {record} {tail}"),
        None => format!("move it to evidence that exists with `urzua fix --pin --apply --ids {record} --replace '{locator}=<new locator>' {tail}"),
    };
    format!(
        "the pin on '{locator}' ({hash}) matches no version on the branch: not the file at the head, nor at any commit since the merge base, and {now}; {remedy}"
    )
}

/// The `Stable-Id` the base copy carried and the head changed or dropped: a
/// record's identity does not change, and a rename that changes it would be a
/// way to look like a new record.
fn stable_id_change(before: &Record, now: &Record) -> Option<String> {
    let sid = |r: &Record| {
        r.header
            .get_reserved("Stable-Id")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let was = sid(before)?;
    match sid(now) {
        Some(is) if is == was => None,
        Some(is) => Some(format!("its Stable-Id changed from {was} to {is} against the merge base's copy (paired by record id or by git's rename detection): a record keeps its Stable-Id; put {was} back")),
        None => Some(format!("its Stable-Id {was} was removed against the merge base's copy (paired by record id or by git's rename detection): a record keeps its Stable-Id; put it back")),
    }
}

/// The change a `--base` run judges: every path it touched, and those it added.
#[derive(Clone, Copy)]
pub struct ChangedPaths<'a> {
    pub changed: Option<&'a [PathBuf]>,
    pub added: Option<&'a [PathBuf]>,
}

/// `diff.pin-changed-unattested`: on a `--base` run, every pin of a changed
/// record that the merge base holds (a renamed record is judged against its
/// copy under the old name) is unchanged at its occurrence or accounted for by
/// tool-written rows; and every pin the change added or moved, in a record new
/// in the diff too, matches a version of its file (`versions`).
pub fn diff_pin_changed_unattested(
    records: &[Record],
    config: &Config,
    full_text: &HashMap<PathBuf, String>,
    base_text: &HashMap<PathBuf, String>,
    paths: ChangedPaths<'_>,
    versions: &PinVersions,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_DIFF_PIN_CHANGED_UNATTESTED;
    let Some(changed) = paths.changed else {
        return not_applicable(RULE_ID);
    };
    let changed: HashSet<&PathBuf> = changed.iter().collect();
    let added: HashSet<&PathBuf> = paths.added.unwrap_or_default().iter().collect();
    let mut findings = Vec::new();
    let (population, examined) = census_records(
        PopulationUnit::Record,
        records.iter().collect(),
        |record| record.path.clone(),
        |record| {
            if !changed.contains(&record.path) {
                return Outcome::Absent;
            }
            let Some(now) = full_text.get(&record.path) else {
                return Outcome::Absent;
            };
            let head = citations(config, record);
            let then = base_text.get(&record.path);
            if then.is_none()
                && !(added.contains(&record.path) && head.iter().any(|p| p.hash.is_some()))
            {
                return Outcome::Absent;
            }
            let mut report = |variant: &'static str, message: String| {
                findings.push(Finding::new(
                    RULE_ID,
                    FindingSeverity::Error,
                    record.path.clone(),
                    ActionSource::new(variant),
                    message,
                ));
            };
            let shown = record.path.display().to_string();
            let mut problems = Vec::new();
            if let Some(then) = then {
                let before = parsed(config, record, then);
                if let Some(message) = stable_id_change(&before, record) {
                    report("stable-id-changed", message);
                }
                let events = added_events(config, record, now, then);
                problems = unattested(&citations(config, &before), &head, &events);
            }
            if let Some(text) = versions.merge_base.get(&record.path) {
                let put_back = citations(config, &parsed(config, record, text));
                problems.retain(|p| p.variant == "pin-removed" || !holds(&put_back, &p.pin));
            }
            for p in &problems {
                report(p.variant, format!("{}; {}", p.what, remedy(p, &shown)));
            }
            for u in versions.unmatched.get(&record.path).into_iter().flatten() {
                let locator = u.pin.locator.display();
                let Some(pin) = head.iter().find(|p| {
                    p.category == u.pin.category
                        && p.locator == locator
                        && p.hash.as_ref() == Some(&u.pin.hash)
                }) else {
                    continue;
                };
                if !problems.iter().any(|p| p.pin == *pin) {
                    report(
                        "pin-matches-no-version",
                        unmatched_message(u, pin, &shown, versions.proposed),
                    );
                }
            }
            Outcome::Examined
        },
    );
    (RuleExecution::ran(RULE_ID, population, examined), findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaa1111111111111111111111111111111111111111111111111111";
    const B: &str = "bbbbbbbbbbbb2222222222222222222222222222222222222222222222222222";
    const C: &str = "cccccccccccc3333333333333333333333333333333333333333333333333333";

    fn occ(entries: &[(&str, Option<&str>)]) -> Vec<Pin> {
        entries
            .iter()
            .map(|(l, h)| Pin {
                item: None,
                category: "code".into(),
                locator: l.to_string(),
                hash: h.map(str::to_string),
            })
            .collect()
    }

    #[test]
    fn a_first_pin_re_pinned_later_in_the_same_change_is_accounted_for() {
        let base = occ(&[("src/u.rs", None)]);
        let head = occ(&[("src/u.rs", Some(B))]);
        let events = [
            Event::First {
                category: None,
                locator: "src/u.rs".into(),
                to: A[..12].into(),
            },
            mv("src/u.rs", &[&A[..12]], &B[..12]),
        ];
        assert!(unattested(&base, &head, &events).is_empty());
        assert_eq!(unattested(&base, &head, &events[..1]).len(), 1);
    }

    #[test]
    fn a_pin_moved_between_the_field_and_an_item_or_reordered_is_unchanged() {
        let base = occ(&[("src/a.rs", Some(A)), ("src/a.rs", Some(B))]);
        let mut head = occ(&[
            ("src/a.rs", None),
            ("src/a.rs", Some(B)),
            ("src/a.rs", Some(A)),
        ]);
        head[2].item = Some(1);
        assert!(unattested(&base, &head, &[]).is_empty());
    }

    fn mv(l: &str, from: &[&str], to: &str) -> Event {
        Event::Move {
            locator: l.into(),
            from: from.iter().map(|s| s.to_string()).collect(),
            to: to.into(),
        }
    }

    fn variants(p: Vec<Problem>) -> Vec<&'static str> {
        p.into_iter().map(|p| p.variant).collect()
    }

    #[test]
    fn a_changed_pin_needs_a_chain_of_rows_with_short_or_full_hashes() {
        let (base, head) = (occ(&[("src/a.rs", Some(A))]), occ(&[("src/a.rs", Some(B))]));
        assert_eq!(
            variants(unattested(&base, &head, &[])),
            ["pin-changed-unattested"]
        );
        for ok in [
            vec![mv("src/a.rs", &[&A[..12]], &B[..12])],
            vec![mv("src/a.rs", &[A], B)],
            vec![
                mv("src/a.rs", &[&A[..12]], &C[..12]),
                mv("src/a.rs", &[&C[..12]], &B[..12]),
            ],
        ] {
            assert!(unattested(&base, &head, &ok).is_empty(), "{ok:?}");
        }
        for reused in [
            mv("src/a.rs", &[&C[..12]], &B[..12]),
            mv("src/b.rs", &[&A[..12]], &B[..12]),
            Event::Renewed {
                locator: "src/b.rs".into(),
                to: B[..12].into(),
            },
        ] {
            assert_eq!(
                unattested(&base, &head, &[reused.clone()]).len(),
                1,
                "{reused:?}"
            );
        }
        let renewed = Event::Renewed {
            locator: "src/a.rs".into(),
            to: B[..12].into(),
        };
        assert!(unattested(&base, &head, &[renewed]).is_empty());
    }

    #[test]
    fn a_hash_copied_from_one_occurrence_to_another_is_a_change() {
        let base = occ(&[("src/a.rs", Some(A)), ("src/a.rs", Some(B))]);
        let head = occ(&[("src/a.rs", Some(B)), ("src/a.rs", Some(B))]);
        assert_eq!(
            variants(unattested(&base, &head, &[])),
            ["pin-changed-unattested"]
        );
    }

    #[test]
    fn added_moved_and_removed_pins_need_their_rows() {
        let base = occ(&[("src/a.rs", Some(A)), ("src/u.rs", None)]);
        let scoped = occ(&[("src/a.rs#f", Some(B)), ("src/u.rs", None)]);
        assert_eq!(
            variants(unattested(&base, &scoped, &[])),
            ["pin-added-unattested", "pin-removed"]
        );
        let replace = Event::Replace {
            from_category: None,
            to_category: None,
            replaced: Replaced {
                from_locator: "src/a.rs".into(),
                from_hash: A.into(),
                to_locator: "src/a.rs#f".into(),
                to_hash: B[..12].into(),
            },
        };
        assert!(unattested(&base, &scoped, &[replace]).is_empty());
        let first = occ(&[("src/a.rs", Some(A)), ("src/u.rs", Some(C))]);
        assert_eq!(
            variants(unattested(&base, &first, &[])),
            ["pin-added-unattested"]
        );
        let pinned = Event::First {
            category: None,
            locator: "src/u.rs".into(),
            to: C[..12].into(),
        };
        assert!(unattested(&base, &first, &[pinned]).is_empty());
        let unpinned = occ(&[("src/a.rs", None), ("src/u.rs", None)]);
        assert_eq!(variants(unattested(&base, &unpinned, &[])), ["pin-removed"]);
        let gone = occ(&[("src/u.rs", None)]);
        assert_eq!(variants(unattested(&base, &gone, &[])), ["pin-removed"]);
        let remove = Event::Remove {
            category: None,
            locator: "src/a.rs".into(),
            hash: A[..12].into(),
        };
        assert!(unattested(&base, &gone, &[remove]).is_empty());
        let plain = occ(&[("src/a.rs", Some(A)), ("src/new.rs", None)]);
        assert!(
            unattested(&base, &plain, &[]).is_empty(),
            "an unpinned locator is not judged"
        );
    }

    #[test]
    fn a_collapsed_duplicate_pin_is_not_a_removal_observed_failing() {
        let base = occ(&[("src/a.rs", Some(A)), ("src/a.rs", Some(A))]);
        let collapsed = occ(&[("src/a.rs", Some(A))]);
        assert!(unattested(&base, &collapsed, &[]).is_empty());
        let mut moved_site = collapsed.clone();
        moved_site[0].item = Some(1);
        assert!(unattested(&base, &moved_site, &[]).is_empty());
        assert_eq!(
            variants(unattested(&base, &occ(&[("src/u.rs", None)]), &[])),
            ["pin-removed", "pin-removed"]
        );
        assert_eq!(
            variants(unattested(&base, &occ(&[("src/a.rs", Some(B))]), &[])),
            ["pin-changed-unattested", "pin-removed"]
        );
        assert_eq!(
            variants(unattested(&base, &occ(&[("src/a.rs#f", Some(A))]), &[])),
            ["pin-added-unattested", "pin-removed", "pin-removed"]
        );
        let two = occ(&[("src/a.rs", Some(A)), ("src/a.rs", Some(B))]);
        assert_eq!(variants(unattested(&two, &collapsed, &[])), ["pin-removed"]);
        assert_eq!(
            variants(unattested(&collapsed, &base, &[])),
            ["pin-added-unattested"]
        );
    }

    fn tier(mut pins: Vec<Pin>, i: usize, category: &str) -> Vec<Pin> {
        pins[i].category = category.into();
        pins
    }

    #[test]
    fn a_collapse_keeps_its_tier_and_its_pin_observed_failing() {
        let both = tier(
            occ(&[("src/a.rs", Some(A)), ("src/a.rs", Some(A))]),
            1,
            "test",
        );
        assert_eq!(
            variants(unattested(&both, &occ(&[("src/a.rs", Some(A))]), &[])),
            ["pin-removed"]
        );
        let base = occ(&[("src/a.rs", Some(A)), ("src/a.rs", Some(A))]);
        let stripped = occ(&[("src/a.rs", Some(A)), ("src/a.rs", None)]);
        assert_eq!(variants(unattested(&base, &stripped, &[])), ["pin-removed"]);
    }

    #[test]
    fn a_pin_moved_to_another_tier_is_not_unchanged_observed_failing() {
        let base = occ(&[("src/a.rs", Some(A))]);
        let swapped = tier(occ(&[("src/a.rs", Some(A))]), 0, "test");
        assert_eq!(
            variants(unattested(&base, &swapped, &[])),
            ["pin-added-unattested", "pin-removed"]
        );
    }

    #[test]
    fn the_rows_the_tools_write_are_read_back() {
        let rebaseline = "2026-11-16 | Re-baselined (attested by t, identity: asserted, actor: agent): re-pinned `src/a.rs` (lines 1-4) aaaaaaaaaaaa -> bbbbbbbbbbbb. Reason: r **Why:** w | **evidence**";
        assert_eq!(
            row_events(rebaseline),
            [mv("src/a.rs", &["aaaaaaaaaaaa"], "bbbbbbbbbbbb")]
        );
        let merge = format!("2026-11-16 | {}t, identity: asserted, actor: agent): both merged sides re-pinned, `src/b.rs` (Realized-by, occurrence 2) ddd and eee -> fff; the new hash is the merged file's. | **evidence**", crate::conflicts::MERGE_ROW_PREFIX);
        assert_eq!(row_events(&merge), [mv("src/b.rs", &["ddd", "eee"], "fff")]);
        let pinned = "2026-11-16 | Pinned (attested by t, identity: asserted, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: src/a.rs@sha256:aaaaaaaaaaaa Reason: r **Why:** w | **evidence**";
        assert_eq!(
            row_events(pinned),
            [Event::First {
                category: None,
                locator: "src/a.rs".into(),
                to: "aaaaaaaaaaaa".into()
            }]
        );
        assert!(row_events("2026-11-16 | Re-baselined by hand | x").is_empty());
    }

    fn row(kind: &str, body: &str) -> String {
        format!("2026-11-16 | {kind}t, identity: asserted, actor: agent): {body} Reason: r **Why:** w | **evidence**")
    }

    fn both_tiers(a: Option<&str>, b: Option<&str>) -> Vec<Pin> {
        tier(occ(&[("src/a.rs", a), ("src/a.rs", b)]), 1, "test")
    }

    #[test]
    fn a_row_names_one_tier_so_the_other_tiers_copy_needs_its_own_observed_failing() {
        let base = both_tiers(Some(A), Some(A));
        let none = Vec::new();
        let removed = |t: &str| {
            row_events(&row(
                crate::fix::pin::REMOVED_ROW_PREFIX,
                &format!("`{t}:src/a.rs`@sha256:{}.", &A[..12]),
            ))
        };
        assert_eq!(
            variants(unattested(&base, &none, &removed("code"))),
            ["pin-removed"]
        );
        assert!(unattested(&base, &none, &[removed("code"), removed("test")].concat()).is_empty());

        let pinned = |t: &str| {
            row_events(&row(
                crate::reverify::PINNED_ROW_PREFIX,
                &format!(
                    "1 locators pinned, 1 file-level, 0 scoped. Evidence: {t}:src/a.rs@sha256:{}",
                    &A[..12]
                ),
            ))
        };
        let unpinned = both_tiers(None, None);
        assert_eq!(
            variants(unattested(&unpinned, &base, &pinned("test"))),
            ["pin-added-unattested"]
        );
        assert!(
            unattested(&unpinned, &base, &[pinned("code"), pinned("test")].concat()).is_empty()
        );

        let replaced = |t: &str| {
            row_events(&row(
                crate::fix::pin::REPLACED_ROW_PREFIX,
                &format!(
                    "`{t}:src/a.rs`@sha256:{} -> `{t}:src/a.rs#f`@sha256:{}.",
                    &A[..12],
                    &B[..12]
                ),
            ))
        };
        let moved_both = tier(
            occ(&[("src/a.rs#f", Some(B)), ("src/a.rs#f", Some(B))]),
            1,
            "test",
        );
        assert_eq!(
            variants(unattested(&base, &moved_both, &replaced("code"))),
            ["pin-added-unattested", "pin-removed"]
        );
    }
}
