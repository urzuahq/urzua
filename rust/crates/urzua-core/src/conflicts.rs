//! `urzua fix --conflicts` (`MILE-284`): a record left unmerged by a merge or
//! rebase is resolved only when every difference between the two sides lies in
//! what a re-pin writes -- the pin hashes of the evidence field and of each
//! Done-means item's evidence clause, the version field and rows added to the
//! revision log. Pure: the CLI reads the three index stages, runs the
//! three-way merge of the normalised texts and hashes the merged evidence.

use crate::fix::Attestation;
use crate::line_edit::LineDoc;
use crate::report::NextAction;

const PIN_MARK: &str = "@sha256:URZUA-MERGED-PIN";
/// Stands for a pinned locator in an item's comparison text: a side that
/// replaced the locator is not a difference in the item.
const LOCATOR_MARK: &str = "URZUA-ITEM-LOCATOR";
const VERSION_MARK: &str = "URZUA-MERGED-VERSION";

/// The three index stages of an unmerged record.
pub struct Stages<'a> {
    pub base: &'a str,
    pub ours: &'a str,
    pub theirs: &'a str,
    /// Theirs keeps its revision-log rows in place: only in a merge, whose
    /// commit is judged against `MERGE_HEAD`. A cherry-pick, a rebase and a
    /// conflict with no such head (a stash pop) are judged against `HEAD`
    /// (ours), so ours keeps them.
    pub rows_in_place_theirs: bool,
}

/// What the record's type declares that a resolution reads.
pub struct Shape<'a> {
    pub evidence_field: &'a str,
    pub version_field: Option<&'a str>,
    pub log_id: &'a crate::config::RevisionLogId,
    /// Already the evidence shape: its `tool_class` is the class written.
    pub log_shape: &'a crate::config::RevisionLogShape,
    /// The classes `version_bump` names; empty when the type declares none.
    pub bump_classes: &'a [String],
    /// The type's Done-means items, `None` when it declares none.
    pub items: Option<&'a crate::rules::ItemsReader>,
}

/// One pin, as each stage records it at one site of the record.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PinSides {
    pub spelling: String,
    /// Where the pin is: the evidence field, or `Done means item <n>`.
    pub site: String,
    /// The locator path, for reading the merged file.
    #[serde(skip)]
    pub path: String,
    /// Which site this is across the stages: the field name, or the item's
    /// text with its occurrence among items of the same text.
    #[serde(skip)]
    key: String,
    /// Which occurrence of this locator within the site, from 0: a locator
    /// written twice in one site is two pins.
    #[serde(skip)]
    occurrence: usize,
    pub base: Option<String>,
    pub ours: Option<String>,
    pub theirs: Option<String>,
    /// Set when one side replaced another locator of this site with this one
    /// while the other side only re-pinned the old locator.
    #[serde(skip)]
    pub moved_from: Option<MovedFrom>,
}

/// The locator a pin replaced on the side that changed it, and what the other
/// side re-pinned that old locator to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedFrom {
    pub spelling: String,
    pub path: String,
    pub other_hash: String,
    /// The side that wrote the new locator is ours (stage 2), else theirs.
    pub changed_by_ours: bool,
}

impl PinSides {
    /// Both sides moved the pin away from the base to different hashes, or one
    /// side wrote this locator in place of another that the other side
    /// re-pinned: only the merged file can say what it pins now.
    pub fn needs_recompute(&self) -> bool {
        self.moved_from.is_some()
            || matches!((&self.ours, &self.theirs), (Some(o), Some(t)) if o != t
            && Some(o) != self.base.as_ref() && Some(t) != self.base.as_ref())
    }

    /// The hash a one-sided or agreed change keeps, `None` when it must be
    /// recomputed.
    fn kept(&self) -> Option<String> {
        if self.needs_recompute() {
            return None;
        }
        match (&self.ours, &self.theirs) {
            (Some(o), Some(t)) if Some(o) == self.base.as_ref() => Some(t.clone()),
            (Some(o), _) => Some(o.clone()),
            (None, t) => t.clone(),
        }
    }
}

/// The normalised stages and what was lifted out of them.
#[derive(Debug)]
pub struct Prepared {
    pub base: String,
    pub ours: String,
    pub theirs: String,
    pub pins: Vec<PinSides>,
    pub versions: (Option<String>, Option<String>),
    /// Every row after the log's first, in the order written back: the
    /// judged side's rows as it has them (theirs in a merge, ours otherwise,
    /// see `Stages::rows_in_place_theirs`), then each row only the other side
    /// has, in that side's order.
    pub rows: Vec<String>,
    /// How many of `rows` the base lacks: the rows the two sides added.
    pub rows_added: usize,
    /// The rows the base lacks, in `rows` order.
    pub added_rows: Vec<String>,
    /// The classes of the rows only ours added, and only theirs: a row the
    /// other side lacks is a change against it, which a version bump may need.
    pub one_sided_classes: (Vec<String>, Vec<String>),
    /// Why the Done-means items differ beyond their pin hashes while a pin in
    /// them moved; such a record is refused.
    pub item_mismatch: Option<String>,
    /// Why a locator both sides replaced with different ones cannot be taken
    /// from either; such a record is refused.
    pub locator_conflict: Option<String>,
}

/// A row with runs of whitespace collapsed, so padding does not make two
/// copies of one row look different.
fn row_key(row: &str) -> String {
    row.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalises the three stages: each pin hash and the version value become a
/// placeholder and every revision-log row after the first is lifted out, so a
/// three-way merge of what is left conflicts exactly when the record's real
/// content does.
pub fn prepare(stages: &Stages<'_>, shape: &Shape<'_>) -> Result<Prepared, String> {
    if [stages.base, stages.ours, stages.theirs]
        .iter()
        .any(|t| t.starts_with('\u{feff}'))
    {
        return Err("the record starts with a byte-order mark (BOM), which the line edits do not handle; remove it".into());
    }
    let mut base = normalise(stages.base, shape)?;
    let ours = normalise(stages.ours, shape)?;
    let theirs = normalise(stages.theirs, shape)?;
    for side in [&ours, &theirs] {
        if let Some(gone) = base
            .rows
            .iter()
            .find(|r| !side.rows.iter().any(|o| row_key(&o.raw) == row_key(&r.raw)))
        {
            return Err(format!(
                "a side removed or rewrote the revision-log row '{}', which a re-pin never does",
                gone.raw.trim()
            ));
        }
    }
    let item_pins = |n: &Normalised| -> Vec<FoundPin> {
        n.pins
            .iter()
            .filter(|p| p.item.is_some())
            .cloned()
            .collect()
    };
    let moved_in_items =
        item_pins(&base) != item_pins(&ours) || item_pins(&ours) != item_pins(&theirs);
    let item_mismatch = moved_in_items
        .then(|| item_difference(&ours.items, &theirs.items))
        .flatten();
    if base.items != ours.items {
        base.pins.retain(|p| p.item.is_none());
    }
    let mut pins = pin_table([&base.pins, &ours.pins, &theirs.pins]);
    let locator_conflict = pair_moved_locators(&mut pins);
    let only = |a: &[LogRow], b: &[LogRow]| -> Vec<String> {
        a.iter()
            .filter(|r| !b.iter().any(|o| row_key(&o.raw) == row_key(&r.raw)))
            .map(|r| r.class.clone())
            .collect()
    };
    let one_sided_classes = (
        only(&ours.rows, &theirs.rows),
        only(&theirs.rows, &ours.rows),
    );
    let (in_place, appended) = if stages.rows_in_place_theirs {
        (&theirs.rows, &ours.rows)
    } else {
        (&ours.rows, &theirs.rows)
    };
    let rows = ordered_rows(in_place, appended);
    let added_rows: Vec<String> = rows
        .iter()
        .filter(|r| !base.rows.iter().any(|b| row_key(&b.raw) == row_key(&r.raw)))
        .map(|r| r.raw.clone())
        .collect();
    let rows_added = added_rows.len();
    Ok(Prepared {
        base: base.text,
        ours: ours.text,
        theirs: theirs.text,
        pins,
        versions: (ours.version, theirs.version),
        rows: rows.into_iter().map(|r| r.raw.clone()).collect(),
        rows_added,
        added_rows,
        one_sided_classes,
        item_mismatch,
        locator_conflict,
    })
}

/// Each pin of the three stages, matched by site, locator and occurrence.
fn pin_table(stages: [&[FoundPin]; 3]) -> Vec<PinSides> {
    let mut pins: Vec<PinSides> = Vec::new();
    for (side, found) in stages.into_iter().enumerate() {
        for f in found {
            let at = match pins.iter().position(|p| {
                p.key == f.key && p.spelling == f.spelling && p.occurrence == f.occurrence
            }) {
                Some(at) => at,
                None => {
                    pins.push(PinSides {
                        spelling: f.spelling.clone(),
                        site: f.site.clone(),
                        path: f.path.clone(),
                        key: f.key.clone(),
                        occurrence: f.occurrence,
                        base: None,
                        ours: None,
                        theirs: None,
                        moved_from: None,
                    });
                    pins.len() - 1
                }
            };
            let slot = match side {
                0 => &mut pins[at].base,
                1 => &mut pins[at].ours,
                _ => &mut pins[at].theirs,
            };
            *slot = Some(f.hash.clone());
        }
    }
    pins
}

/// Names a new locator that could replace more than one dropped locator of the
/// same file at its site, or a dropped one two new locators could replace: which
/// pairs with which would depend on the order they are written in. Such new
/// locators are left unpaired and the record is refused.
fn ambiguous_pairing(pins: &[PinSides], handled: &mut Vec<usize>) -> Option<String> {
    let one_sided = |p: &PinSides| match (&p.ours, &p.theirs, &p.base) {
        (Some(_), None, None) => Some(true),
        (None, Some(_), None) => Some(false),
        _ => None,
    };
    let candidates = |i: usize| -> Vec<usize> {
        let Some(by_ours) = one_sided(&pins[i]) else {
            return Vec::new();
        };
        (0..pins.len())
            .filter(|&j| {
                let o = &pins[j];
                j != i
                    && o.key == pins[i].key
                    && o.path == pins[i].path
                    && o.base.is_some()
                    && if by_ours { &o.ours } else { &o.theirs }.is_none()
            })
            .collect()
    };
    let mut conflict = None;
    for i in 0..pins.len() {
        let mine = candidates(i);
        let shared = mine.iter().any(|&j| {
            (0..pins.len())
                .filter(|&k| {
                    one_sided(&pins[k]) == one_sided(&pins[i]) && candidates(k).contains(&j)
                })
                .count()
                > 1
        });
        if mine.len() > 1 || shared {
            handled.push(i);
            conflict.get_or_insert(format!(
                "'{}' in {} could replace more than one dropped locator of the same file, or share one with another new locator, so which pin it replaces depends on the order they are written in; resolve it by hand",
                pins[i].spelling, pins[i].site
            ));
        }
    }
    conflict
}

/// Marks each pin one side wrote in place of a locator the other side only
/// re-pinned (`moved_from`), and names a locator both sides dropped and
/// replaced with different ones, which neither side wins. A locator of the
/// same file is paired first, so a pin is never matched with an unrelated
/// file's; one left over is paired with any dropped locator of its site, which
/// is a move to another file and is refused later.
fn pair_moved_locators(pins: &mut [PinSides]) -> Option<String> {
    let mut taken: Vec<usize> = Vec::new();
    let mut handled: Vec<usize> = Vec::new();
    let mut conflict = ambiguous_pairing(pins, &mut handled);
    for same_path in [true, false] {
        for i in 0..pins.len() {
            let by_ours = match (&pins[i].ours, &pins[i].theirs, &pins[i].base) {
                (Some(_), None, None) => true,
                (None, Some(_), None) => false,
                _ => continue,
            };
            let new = &pins[i];
            let old = (0..pins.len()).find(|&j| {
                let o = &pins[j];
                j != i
                    && !handled.contains(&i)
                    && !taken.contains(&j)
                    && o.key == new.key
                    && (o.path == new.path) == same_path
                    && o.base.is_some()
                    && if by_ours { &o.ours } else { &o.theirs }.is_none()
            });
            let Some(j) = old else { continue };
            taken.push(j);
            handled.push(i);
            let other = if by_ours {
                &pins[j].theirs
            } else {
                &pins[j].ours
            };
            match other {
                Some(h) if Some(h) != pins[j].base.as_ref() => {
                    pins[i].moved_from = Some(MovedFrom {
                        spelling: pins[j].spelling.clone(),
                        path: pins[j].path.clone(),
                        other_hash: h.clone(),
                        changed_by_ours: by_ours,
                    });
                }
                Some(_) => {}
                None => {
                    let rival = pins.iter().find(|r| {
                        r.key == pins[i].key
                            && r.base.is_none()
                            && if by_ours { &r.theirs } else { &r.ours }.is_some()
                            && if by_ours { &r.ours } else { &r.theirs }.is_none()
                    });
                    if let Some(r) = rival {
                        let (ours, theirs) = if by_ours {
                            (&pins[i], r)
                        } else {
                            (r, &pins[i])
                        };
                        conflict.get_or_insert(format!(
                            "both sides dropped the locator '{}' in {} and each added a different one (ours: '{}'; theirs: '{}'); resolve it by hand",
                            pins[j].spelling, pins[i].site, ours.spelling, theirs.spelling
                        ));
                    }
                }
            }
        }
    }
    conflict
}

/// The rows of the side the commit is judged against, in its own order, then
/// each row only the other side has (a row written twice is two rows): the result differs from that side only by
/// rows appended to its log, which is what a decided record's log may take
/// (`section.decided-body-changed`).
fn ordered_rows<'r>(in_place: &'r [LogRow], appended: &'r [LogRow]) -> Vec<&'r LogRow> {
    let mut out: Vec<&LogRow> = in_place.iter().collect();
    let mut shared: Vec<String> = in_place.iter().map(|r| row_key(&r.raw)).collect();
    for row in appended {
        match shared.iter().position(|k| *k == row_key(&row.raw)) {
            Some(i) => drop(shared.swap_remove(i)),
            None => out.push(row),
        }
    }
    out
}

/// The first Done-means item that differs between the two sides once pin
/// hashes are masked, named for the refusal.
fn item_difference(ours: &[ItemLines], theirs: &[ItemLines]) -> Option<String> {
    let n = (0..ours.len().max(theirs.len())).find(|&i| ours.get(i) != theirs.get(i))?;
    let text = |side: &[ItemLines]| {
        side.get(n).map_or("(no such item)".to_string(), |i| {
            i.text.chars().take(80).collect()
        })
    };
    Some(format!(
        "Done means item {} differs between the two sides beyond its pin hashes (ours: '{}'; theirs: '{}'): an item's text, waiver, locators or the items' order changed while a pin in the items moved; resolve it by hand",
        n + 1,
        text(ours),
        text(theirs)
    ))
}

struct LogRow {
    raw: String,
    class: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FoundPin {
    site: String,
    key: String,
    /// The item's position, for items.
    item: Option<usize>,
    spelling: String,
    path: String,
    hash: String,
    occurrence: usize,
}

/// An item's masked lines: equal on two sides when only pin hashes differ.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ItemLines {
    text: String,
    lines: Vec<String>,
}

struct Normalised {
    text: String,
    pins: Vec<FoundPin>,
    version: Option<String>,
    rows: Vec<LogRow>,
    items: Vec<ItemLines>,
}

/// How many lines the front matter takes, its closing `---` included; 0 when
/// there is none.
fn header_lines(doc: &LineDoc) -> usize {
    let end = header_end(doc);
    if end > 1 {
        end
    } else {
        0
    }
}

/// The 1-based lines of the evidence field: its key line and any indented
/// continuation lines of a value folded over several lines.
fn field_lines(doc: &LineDoc, header: usize, field: &str) -> Vec<usize> {
    let key = format!("{field}:");
    let Some(first) = (2..header).find(|n| doc.line(*n).is_some_and(|l| l.starts_with(&key)))
    else {
        return Vec::new();
    };
    let mut lines = vec![first];
    lines.extend(
        (first + 1..header)
            .take_while(|n| doc.line(*n).is_some_and(|l| l.starts_with([' ', '\t']))),
    );
    lines
}

/// Each `(item position, item key, clause line)` of the record's Done-means
/// items that carry an evidence clause, and every item's masked identity.
fn item_clauses(
    content: &str,
    header: usize,
    shape: &Shape<'_>,
) -> Vec<(usize, String, crate::done_items::Item)> {
    let Some(reader) = shape.items else {
        return Vec::new();
    };
    let items = reader.items(content, header).items;
    let mut seen: Vec<String> = Vec::new();
    items
        .into_iter()
        .map(|item| {
            let text = item.text.trim().to_string();
            let occurrence = seen.iter().filter(|t| **t == text).count();
            seen.push(text.clone());
            (item.n, format!("item\u{1f}{text}\u{1f}{occurrence}"), item)
        })
        .collect()
}

/// Masks the pins of each Done-means item's evidence clause, adding them to
/// `pins`, and returns every item's masked identity.
fn mask_items(
    doc: &mut LineDoc,
    content: &str,
    header: usize,
    shape: &Shape<'_>,
    pins: &mut Vec<FoundPin>,
) -> Vec<ItemLines> {
    let mut items = Vec::new();
    for (position, key, item) in item_clauses(content, header, shape) {
        let mut marks: Vec<String> = Vec::new();
        if let Some(clause) = &item.evidence {
            let line = doc.line(clause.line).unwrap_or_default().to_string();
            if let Some(at) = line.rfind(clause.text.as_str()) {
                let (masked, found) = mask_pins(&line[at..], &line[at..], &mut Vec::new());
                marks = found
                    .iter()
                    .map(|(spelling, _, _, occurrence)| pin_mark(spelling, *occurrence))
                    .collect();
                pins.extend(
                    found
                        .into_iter()
                        .map(|(spelling, path, hash, occurrence)| FoundPin {
                            site: site_name(&format!("Done means item {position}"), occurrence),
                            occurrence,
                            key: key.clone(),
                            item: Some(position),
                            spelling,
                            path,
                            hash,
                        }),
                );
                doc.replace_line(clause.line, format!("{}{masked}", &line[..at]));
            }
        }
        let mut lines: Vec<usize> = [
            Some(item.line),
            item.evidence.as_ref().map(|c| c.line),
            item.waiver.as_ref().map(|w| w.line),
        ]
        .into_iter()
        .flatten()
        .collect();
        lines.dedup();
        items.push(ItemLines {
            text: item.text.clone(),
            lines: lines
                .iter()
                .map(|n| {
                    let line = doc.line(*n).unwrap_or_default().to_string();
                    marks.iter().fold(line, |l, m| l.replace(m, LOCATOR_MARK))
                })
                .collect(),
        });
    }
    items
}

fn normalise(content: &str, shape: &Shape<'_>) -> Result<Normalised, String> {
    let mut doc = LineDoc::parse(content);
    let header = header_lines(&doc);
    let mut pins = Vec::new();
    let mut version = None;
    let version_key = shape.version_field.map(|v| format!("{v}:"));
    let fields = field_lines(&doc, header, shape.evidence_field);
    let mut seen = Vec::new();
    for n in &fields {
        let line = doc.line(*n).unwrap_or_default().to_string();
        let value = if *n == fields[0] {
            &line[shape.evidence_field.len() + 1..]
        } else {
            line.as_str()
        };
        let (text, found) = mask_pins(&line, value, &mut seen);
        pins.extend(
            found
                .into_iter()
                .map(|(spelling, path, hash, occurrence)| FoundPin {
                    site: site_name(shape.evidence_field, occurrence),
                    occurrence,
                    key: shape.evidence_field.to_string(),
                    item: None,
                    spelling,
                    path,
                    hash,
                }),
        );
        doc.replace_line(*n, text);
    }
    for n in 2..header.max(1) {
        let line = doc.line(n).unwrap_or_default().to_string();
        if let Some(value) = version_key.as_deref().and_then(|k| line.strip_prefix(k)) {
            let (start, end) = crate::fix::value_range(&line, line.len() - value.len());
            version = Some(line[start..end].to_string());
            let after = line[end..].trim_end();
            doc.replace_line(n, format!("{}{VERSION_MARK}{after}", &line[..start]));
        }
    }
    let items = mask_items(&mut doc, content, header, shape, &mut pins);
    let log = crate::rules::find_revision_log_entries(content, shape.log_id, shape.log_shape)
        .ok_or("the record has no revision log")?
        .map_err(|p| p.message)?;
    let mut rows = Vec::new();
    for entry in log.entries.iter().skip(1).rev() {
        rows.push(LogRow {
            raw: doc.line(entry.line).unwrap_or_default().to_string(),
            class: crate::config::strip_emphasis(&entry.change_class).to_string(),
        });
        doc.remove_line(entry.line);
    }
    rows.reverse();
    Ok(Normalised {
        text: doc.to_string(),
        pins,
        version,
        rows,
        items,
    })
}

/// The 1-based line of the front matter's closing `---`, or 1 when there is
/// no front matter.
fn header_end(doc: &LineDoc) -> usize {
    if doc.line(1).map(str::trim_end) != Some("---") {
        return 1;
    }
    (2..)
        .take_while(|n| doc.line(*n).is_some())
        .find(|n| doc.line(*n).map(str::trim_end) == Some("---"))
        .unwrap_or(1)
}

fn site_name(site: &str, occurrence: usize) -> String {
    if occurrence == 0 {
        site.to_string()
    } else {
        format!("{site}, occurrence {}", occurrence + 1)
    }
}

/// The placeholder of one occurrence of a locator: the same on every side
/// when the locator sits at the same position of the same site.
fn pin_mark(spelling: &str, occurrence: usize) -> String {
    format!("{spelling}{PIN_MARK}-{occurrence}")
}

/// `text` with the first exact occurrence of `old` at or after byte `from`
/// replaced by `new` (a path character before it, or an alphanumeric after
/// it, is not a match), and the byte after the replacement.
fn replace_first(text: &str, old: &str, new: &str, from: usize) -> Option<(String, usize)> {
    let path_char = |c: char| c.is_alphanumeric() || "_./-~@+%".contains(c);
    text[from..]
        .match_indices(old)
        .map(|(at, _)| at + from)
        .find(|&at| {
            text[..at].chars().next_back().is_none_or(|c| !path_char(c))
                && text[at + old.len()..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_ascii_alphanumeric())
        })
        .map(|at| {
            (
                format!("{}{new}{}", &text[..at], &text[at + old.len()..]),
                at + new.len(),
            )
        })
}

/// `line` with each pin hash in `value` masked, one occurrence at a time, and
/// each pin's spelling, path, hash and occurrence within the site; `seen`
/// counts the spellings already met in the site.
fn mask_pins(
    line: &str,
    value: &str,
    seen: &mut Vec<String>,
) -> (String, Vec<(String, String, String, usize)>) {
    let unquoted = value.trim().trim_matches(|c| c == '\'' || c == '"');
    let mut text = line.to_string();
    let mut cursor = line.len() - value.len();
    let mut pins = Vec::new();
    for entry in crate::locator::realized_by_locators(unquoted) {
        let Ok(locator) = entry.parsed else { continue };
        let Some(crate::locator::Anchor::Pin(hash)) = locator.anchor else {
            continue;
        };
        let occurrence = seen.iter().filter(|s| **s == locator.spelling).count();
        let old = format!("{}@sha256:{hash}", locator.spelling);
        let new = pin_mark(&locator.spelling, occurrence);
        if let Some((masked, end)) = replace_first(&text, &old, &new, cursor) {
            text = masked;
            cursor = end;
            seen.push(locator.spelling.clone());
            pins.push((locator.spelling, locator.path, hash, occurrence));
        }
    }
    (text, pins)
}

/// The merged hash of a pin both sides moved, by its index in `Prepared::pins`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recomputed {
    pub index: usize,
    pub hash: String,
    /// Git could not merge the pinned file; the hash is of the file as merged
    /// by hand in the working tree, not of an automatic merge.
    pub by_hand: bool,
}

/// A pin as the resolution leaves it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PinOutcome {
    pub locator: String,
    pub site: String,
    pub base: Option<String>,
    pub ours: Option<String>,
    pub theirs: Option<String>,
    pub merged: String,
    pub recomputed: bool,
    /// The recomputed hash is of the pinned file merged by hand.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub merged_by_hand: bool,
    /// The locator this one replaced on the side that changed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_from: Option<String>,
    /// What the other side re-pinned that old locator to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_from_pin: Option<String>,
}

/// The resolved record and what it holds.
#[derive(Debug)]
pub struct Resolved {
    pub content: String,
    pub pins: Vec<PinOutcome>,
    pub version: Option<String>,
    pub rows_kept: usize,
}

/// The higher of two versions compared as dot-separated numbers; an error
/// when either is not one, since a guess would be a silent edit.
pub fn higher_version(a: &str, b: &str) -> Result<String, String> {
    let parse = |v: &str| -> Option<Vec<u64>> {
        v.trim_matches(|c| c == '\'' || c == '"')
            .split('.')
            .map(|p| p.parse().ok())
            .collect()
    };
    match (parse(a), parse(b)) {
        (Some(x), Some(y)) => Ok(if y > x { b } else { a }.to_string()),
        _ => Err(format!(
            "the two sides' versions '{a}' and '{b}' are not dot-separated numbers, so the higher cannot be chosen"
        )),
    }
}

/// Builds the resolved record from the clean merge of the normalised texts:
/// pins restored at their sites (each recomputed one from `recomputed`, by
/// its index in `prepared.pins`), the higher version, the rows in
/// `prepared.rows` order and, when a pin was recomputed or the merge set a
/// version neither side had, one machine-written row saying so.
pub fn rebuild(
    merged: &str,
    prepared: &Prepared,
    recomputed: &[Recomputed],
    shape: &Shape<'_>,
    today: &str,
    attestation: &Attestation,
) -> Result<Resolved, String> {
    let (mut text, pins) = restore_pins(merged, prepared, recomputed, shape)?;
    let recomputed_any = pins.iter().any(|p| p.recomputed);
    let version = merged_version(prepared, shape, recomputed_any)?;
    let note = version_set_by_merge(prepared, version.as_deref());
    if let Some(v) = &version {
        text = text.replace(VERSION_MARK, v);
    }
    let mut doc = LineDoc::parse(&text);
    let log = crate::rules::find_revision_log_entries(&text, shape.log_id, shape.log_shape)
        .ok_or("the merged record has no revision log")?
        .map_err(|p| p.message)?;
    let mut after = log
        .entries
        .last()
        .map(|e| e.line)
        .ok_or("the merged record's revision log has no first row to keep the others after")?;
    for row in &prepared.rows {
        doc.insert_after(after, row.clone());
        after += 1;
    }
    let moved: Vec<&PinOutcome> = pins.iter().filter(|p| p.recomputed).collect();
    let narrative = match (moved.is_empty(), note) {
        (false, note) => Some(merge_narrative(&moved, attestation, note.as_deref())),
        (true, Some(note)) => Some(format!(
            "{VERSION_ROW_PREFIX}{}): {note} **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten.",
            attestation.label()
        )),
        (true, None) => None,
    };
    if let Some(narrative) = narrative {
        crate::fix::append_log_rows(
            &mut doc,
            shape.log_id,
            shape.log_shape,
            today,
            &[narrative],
            "record a resolution on merge",
        )?;
    }
    Ok(Resolved {
        content: doc.to_string(),
        pins,
        version,
        rows_kept: prepared.rows_added,
    })
}

/// The merged text with each pin placed back at its site, and each pin's
/// outcome.
fn restore_pins(
    merged: &str,
    prepared: &Prepared,
    recomputed: &[Recomputed],
    shape: &Shape<'_>,
) -> Result<(String, Vec<PinOutcome>), String> {
    let mut doc = LineDoc::parse(merged);
    let header = header_lines(&doc);
    let mut sites: Vec<(usize, String)> = field_lines(&doc, header, shape.evidence_field)
        .into_iter()
        .map(|n| (n, shape.evidence_field.to_string()))
        .collect();
    sites.extend(
        item_clauses(merged, header, shape)
            .into_iter()
            .filter_map(|(_, key, item)| item.evidence.map(|c| (c.line, key))),
    );
    let mut pins = Vec::new();
    for (i, p) in prepared.pins.iter().enumerate() {
        let mark = pin_mark(&p.spelling, p.occurrence);
        let lines: Vec<usize> = sites
            .iter()
            .filter(|(n, key)| *key == p.key && doc.line(*n).is_some_and(|l| l.contains(&mark)))
            .map(|(n, _)| *n)
            .collect();
        if lines.is_empty() {
            continue;
        }
        let (merged_hash, merged_by_hand) = match p.kept() {
            Some(h) => (h, false),
            None => recomputed
                .iter()
                .find(|r| r.index == i)
                .map(|r| (r.hash.clone(), r.by_hand))
                .ok_or_else(|| format!("no merged hash for '{}' ({})", p.spelling, p.site))?,
        };
        let pinned = format!("{}@sha256:{merged_hash}", p.spelling);
        for n in lines {
            let line = doc.line(n).unwrap_or_default().to_string();
            doc.replace_line(
                n,
                replace_first(&line, &mark, &pinned, 0).map_or(line, |(t, _)| t),
            );
        }
        pins.push(PinOutcome {
            locator: p.spelling.clone(),
            site: p.site.clone(),
            base: p.base.clone(),
            ours: p.ours.clone(),
            theirs: p.theirs.clone(),
            merged: merged_hash,
            recomputed: p.needs_recompute(),
            merged_by_hand,
            moved_from: p.moved_from.as_ref().map(|m| m.spelling.clone()),
            moved_from_pin: p.moved_from.as_ref().map(|m| m.other_hash.clone()),
        });
    }
    let text = doc.to_string();
    if text.contains(PIN_MARK) {
        return Err(
            "a pin of the merged record could not be placed back at its site; resolve it by hand"
                .into(),
        );
    }
    Ok((text, pins))
}

/// What the merge row says when the merge set a version neither side
/// had (a bump above the higher side's): the number, why, and each version a
/// row added by one side states that the merge superseded. `None` when the
/// version is one side's, which needs no row.
fn version_set_by_merge(prepared: &Prepared, final_version: Option<&str>) -> Option<String> {
    let (Some(o), Some(t)) = &prepared.versions else {
        return None;
    };
    let final_version = final_version?;
    if numbers(o) == numbers(final_version) || numbers(t) == numbers(final_version) {
        return None;
    }
    let bare = |v: &str| v.trim_matches(|c| c == '\'' || c == '"').to_string();
    let higher = higher_version(o, t).ok()?;
    let mut stated: Vec<String> = Vec::new();
    for v in [bare(o), bare(t)] {
        if !stated.contains(&v) && prepared.added_rows.iter().any(|r| states_version(r, &v)) {
            stated.push(v);
        }
    }
    let superseded = if stated.is_empty() {
        String::new()
    } else {
        let (rows, verb) = if stated.len() == 1 {
            ("A row added on a branch states version", "was")
        } else {
            ("Rows added on the branches state versions", "were")
        };
        format!(
            " {rows} {}, which {verb} true there and {} superseded by this merge.",
            stated.join(" and "),
            if verb == "was" { "is" } else { "are" }
        )
    };
    Some(format!(
        "`Version` is set to {} by this merge, the next number above the higher side's {}, because `version_bump` requires a new version for the rows this merge combines.{superseded}",
        bare(final_version),
        bare(&higher)
    ))
}

fn states_version(row: &str, version: &str) -> bool {
    let lower = row.to_ascii_lowercase();
    if !(lower.contains("version") || lower.contains("bump")) {
        return false;
    }
    let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_digit() || c == '.'));
    row.match_indices(version).any(|(at, _)| {
        let before = row[..at].chars().next_back();
        let after = row[at + version.len()..].chars().next();
        edge(before)
            && (edge(after)
                || (after == Some('.') && edge(row[at + version.len() + 1..].chars().next())))
    })
}

/// The higher version, bumped once more when the rows this merge adds against
/// a side are of a class `version_bump` names and the version would not
/// otherwise differ from that side's (`revision-log.version-bump-required`).
fn merged_version(
    prepared: &Prepared,
    shape: &Shape<'_>,
    merge_row: bool,
) -> Result<Option<String>, String> {
    let bumps = |classes: &[String]| classes.iter().any(|c| shape.bump_classes.contains(c));
    let written = merge_row && bumps(std::slice::from_ref(&shape.log_shape.tool_class));
    let (ours_only, theirs_only) = &prepared.one_sided_classes;
    let (ours, theirs) = &prepared.versions;
    let (Some(o), Some(t)) = (ours, theirs) else {
        return Ok(ours.clone().or(theirs.clone()));
    };
    let higher = higher_version(o, t)?;
    let same = |a: &str, b: &str| numbers(a) == numbers(b);
    let must_leave_ours = written || bumps(theirs_only);
    let must_leave_theirs = written || bumps(ours_only);
    if (must_leave_ours && same(&higher, o)) || (must_leave_theirs && same(&higher, t)) {
        return Ok(Some(bump_version(&higher)));
    }
    Ok(Some(higher))
}

fn numbers(v: &str) -> Option<Vec<u64>> {
    v.trim_matches(|c| c == '\'' || c == '"')
        .split('.')
        .map(|p| p.parse().ok())
        .collect()
}

/// `v` with its last number incremented, quoting kept.
pub fn bump_version(v: &str) -> String {
    let at = v.rfind(|c: char| c.is_ascii_digit()).map_or(0, |i| i + 1);
    let start = v[..at]
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| i + 1);
    let n: u64 = v[start..at].parse().unwrap_or(0);
    format!("{}{}{}", &v[..start], n + 1, &v[at..])
}

/// What starts the row `fix --conflicts` writes; `merge_row_locators` parses it.
pub const MERGE_ROW_PREFIX: &str = "Pin recomputed on merge (attested by ";

/// What starts the row `fix --conflicts` writes when it recomputed no pin but
/// set a version neither side had.
pub const VERSION_ROW_PREFIX: &str = "Version set on merge (attested by ";

/// Whether `row` is one `fix --conflicts` writes.
pub fn is_machine_row(row: &str) -> bool {
    merge_row_locators(row).is_some() || row.contains(VERSION_ROW_PREFIX)
}

/// The locators a merge row names as recomputed, or `None` when `row` is not one.
pub fn merge_row_locators(row: &str) -> Option<Vec<String>> {
    let mut out: Vec<String> = merge_row_pins(row)?
        .into_iter()
        .map(|p| p.locator)
        .collect();
    out.dedup();
    Some(out)
}

/// The re-pins a merge row names, each `` `locator` a and b -> merged ``, or
/// `None` when `row` is not one.
pub fn merge_row_pins(row: &str) -> Option<Vec<crate::fix::RowPin>> {
    let at = row.find(MERGE_ROW_PREFIX)?;
    let rest = &row[at..];
    let list = rest
        .split_once("re-pinned, ")?
        .1
        .split_once("; the new hash")?
        .0;
    Some(
        list.split(", `")
            .filter_map(|item| item.trim_start_matches('`').split_once('`'))
            .map(|(loc, tail)| {
                let (sides, to) = tail.split_once(" -> ").unwrap_or((tail, ""));
                // The site in parentheses before the hashes, `(Realized-by)`.
                let sides = match sides.trim().starts_with('(') {
                    true => sides.rsplit_once(") ").map_or(sides, |(_, h)| h),
                    false => sides,
                };
                crate::fix::RowPin {
                    locator: loc.to_string(),
                    from: sides
                        .split(" and ")
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect(),
                    to: to.trim().to_string(),
                }
            })
            .collect(),
    )
}

fn merge_narrative(moved: &[&PinOutcome], attestation: &Attestation, note: Option<&str>) -> String {
    let short = |h: &Option<String>| {
        h.as_deref()
            .map(|h| h.get(..12).unwrap_or(h).to_string())
            .unwrap_or_default()
    };
    let list = moved
        .iter()
        .map(|p| {
            let mut sides = match &p.moved_from_pin {
                Some(old) => [
                    short(&p.ours.clone().or(p.theirs.clone())),
                    short(&Some(old.clone())),
                ],
                None => [short(&p.ours), short(&p.theirs)],
            };
            // A moved pin lists the changed locator's hash first, then the old one's.
            if p.moved_from_pin.is_none() {
                sides.sort();
            }
            format!(
                "`{}` ({}) {} and {} -> {}",
                p.locator,
                p.site,
                sides[0],
                sides[1],
                short(&Some(p.merged.clone()))
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let lead = if moved.iter().any(|p| p.moved_from.is_some()) {
        "the merged sides narrowed or re-pinned"
    } else {
        "both merged sides re-pinned"
    };
    let commits = if lead.starts_with("both") {
        "re-pinned commits"
    } else {
        "commits"
    };
    let by_hand: Vec<String> = moved
        .iter()
        .filter(|p| p.merged_by_hand)
        .map(|p| format!("`{}`", p.locator))
        .collect();
    let origin = match (by_hand.len(), moved.len()) {
        (0, _) => format!("which is git's automatic merge of the two {commits}"),
        (n, m) if n == m => format!(
            "which is the pinned file as merged by hand in the working tree, because git could not merge the two {commits} of it automatically"
        ),
        _ => format!(
            "which is git's automatic merge of the two {commits}, except for {}, which git could not merge automatically and whose hash is the file as merged by hand in the working tree",
            by_hand.join(", ")
        ),
    };
    let moved = moved
        .iter()
        .filter_map(|p| {
            let old = p.moved_from.as_ref()?;
            Some(format!(
                "`{}` ({}) replaced `{old}` on one side while the other side re-pinned `{old}` (its hash is the second one listed for `{}`).",
                p.locator, p.site, p.locator
            ))
        })
        .collect::<Vec<_>>()
        .join(" ");
    let note = [moved.as_str(), note.unwrap_or_default()]
        .iter()
        .filter(|n| !n.is_empty())
        .map(|n| format!(" {n}"))
        .collect::<String>();
    format!(
        "{MERGE_ROW_PREFIX}{}): {lead}, {list}; the new hash is the merged file's, {origin}. No person wrote a reason for the merged state.{note} **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin.",
        attestation.label()
    )
}

/// The first line of a conflicted three-way merge's output that lies inside a
/// conflict, for the refusal: the placeholders say where it is not.
pub fn first_conflict_line(merged: &str) -> Option<String> {
    let mut lines = merged.lines();
    lines.find(|l| l.starts_with("<<<<<<<"))?;
    lines
        .find(|l| !l.starts_with("=======") && !l.starts_with("|||||||"))
        .map(|l| l.trim().chars().take(80).collect())
}

/// Whether `content` still carries a conflict marker line, so a record git
/// lists as unmerged but already resolved by hand is left for staging.
pub fn has_conflict_markers(content: &str) -> bool {
    content.lines().any(|l| l.starts_with("<<<<<<< "))
        && content.lines().any(|l| l.starts_with(">>>>>>> "))
}

/// How a refusal to write into an unmerged record begins.
pub const UNMERGED_REFUSAL: &str = "the record still has the conflict markers a merge left in it";

/// The command to run first when one of `errors` is that refusal.
pub fn resolve_first<'e>(errors: impl IntoIterator<Item = &'e str>) -> Option<NextAction> {
    errors
        .into_iter()
        .any(|e| e.contains(UNMERGED_REFUSAL))
        .then(resolve_action)
}

pub fn resolve_action() -> NextAction {
    NextAction::runs_as_printed(
        ["urzua", "fix", "--conflicts"],
        "lists which unmerged records it can resolve",
    )
}

/// Whether `content` holds conflict markers outside a fenced code block, where
/// they are not a quotation.
pub fn has_unquoted_conflict_markers(content: &str) -> bool {
    let mut fences = crate::section::Fences::for_log();
    let prose: Vec<&str> = content.lines().filter(|l| fences.is_prose(l)).collect();
    has_conflict_markers(&prose.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_a_side_holds_twice_stays_twice() {
        let rows = |texts: &[&str]| -> Vec<LogRow> {
            texts
                .iter()
                .map(|t| LogRow {
                    raw: t.to_string(),
                    class: String::new(),
                })
                .collect()
        };
        let merged = |a: &[&str], b: &[&str]| -> Vec<String> {
            let (a, b) = (rows(a), rows(b));
            ordered_rows(&a, &b).iter().map(|r| r.raw.clone()).collect()
        };
        assert_eq!(merged(&["x", "x", "y"], &["x", "z"]), ["x", "x", "y", "z"]);
        assert_eq!(merged(&["x"], &["x", "x  "]), ["x", "x  "]);
    }

    #[test]
    fn markers_after_an_inline_span_of_three_backticks_are_not_a_quotation() {
        let markers = "<<<<<<< a\nx\n=======\ny\n>>>>>>> b\n";
        assert!(has_unquoted_conflict_markers(&format!(
            "```urzua check``` runs it.\n{markers}"
        )));
        assert!(!has_unquoted_conflict_markers(&format!(
            "```\n{markers}```\n"
        )));
    }

    fn pin(base: &str, ours: &str, theirs: &str) -> PinSides {
        PinSides {
            spelling: "src/a.rs".into(),
            site: "Realized-by".into(),
            path: "src/a.rs".into(),
            key: "Realized-by".into(),
            occurrence: 0,
            base: Some(base.into()),
            ours: Some(ours.into()),
            theirs: Some(theirs.into()),
            moved_from: None,
        }
    }

    #[test]
    fn only_a_pin_both_sides_moved_apart_is_recomputed() {
        assert!(pin("a", "b", "c").needs_recompute());
        assert!(!pin("a", "a", "c").needs_recompute());
        assert_eq!(pin("a", "a", "c").kept().as_deref(), Some("c"));
        assert_eq!(pin("a", "b", "a").kept().as_deref(), Some("b"));
        assert!(!pin("a", "b", "b").needs_recompute());
    }

    #[test]
    fn a_version_bump_increments_the_last_number_and_keeps_quotes() {
        assert_eq!(bump_version("'0.52'"), "'0.53'");
        assert_eq!(bump_version("2"), "3");
        assert_eq!(bump_version("1.9"), "1.10");
    }

    #[test]
    fn a_merge_row_names_its_locators_and_other_rows_do_not() {
        let row = format!("> | 2026-11-16 | {MERGE_ROW_PREFIX}t, identity: asserted, actor: agent): both merged sides re-pinned, `src/a.rs` aaa and bbb -> ccc, `src/b.rs#f` d and e -> f; the new hash is the merged file's. | **evidence** |");
        assert_eq!(
            merge_row_locators(&row).unwrap(),
            vec!["src/a.rs", "src/b.rs#f"]
        );
        assert!(merge_row_locators("> | 2026-11-16 | Re-baselined. | **x** |").is_none());
    }

    #[test]
    fn a_row_states_a_version_only_beside_the_word_version_or_bump() {
        assert!(states_version("> | d | Bumped to 2. | x |", "2"));
        assert!(states_version("> | d | `Version` 1.2 -> 1.3. | x |", "1.3"));
        assert!(!states_version("> | d | Bumped to 12. | x |", "2"));
        assert!(!states_version("> | d | Fixed 2 typos. | x |", "2"));
    }

    fn row(raw: &str) -> LogRow {
        LogRow {
            raw: raw.into(),
            class: String::new(),
        }
    }

    #[test]
    fn the_judged_sides_rows_keep_their_places_and_the_others_follow() {
        let in_place = [row("b0"), row("m1"), row("m2")];
        let appended = [row("b0"), row("y1"), row("y0")];
        let order: Vec<&str> = ordered_rows(&in_place, &appended)
            .iter()
            .map(|r| r.raw.as_str())
            .collect();
        assert_eq!(order, ["b0", "m1", "m2", "y1", "y0"]);
    }

    #[test]
    fn rows_differing_only_in_padding_are_one_row() {
        assert_eq!(row_key("> |  a  | b |"), row_key("> | a | b |"));
    }

    #[test]
    fn the_higher_version_is_numeric_and_a_non_number_is_refused() {
        assert_eq!(higher_version("1.9", "1.10").unwrap(), "1.10");
        assert_eq!(higher_version("'3'", "'2'").unwrap(), "'3'");
        assert!(higher_version("draft", "2").is_err());
    }
}
