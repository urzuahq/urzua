//! `urzua fix --pin --add`: a locator added to the record as it is on disk and
//! pinned in the same write. The editor hook refuses an edit that carries an
//! unpinned scoped locator or a typed hash, so this is how evidence gets in.

use std::path::Path;

use urzua_core::config::{Config, RelationRole};
use urzua_core::fix::evidence_add::{add_locators, add_to_item};
use urzua_core::fix::{PinRead, RecordForm};
use urzua_core::locator::{self, parse_locator, Locator};
use urzua_core::placeholders::PIN_REASON;
use urzua_core::record::Record;
use urzua_core::report::{attested_apply, NextAction};
use urzua_core::reverify::{apply_reverify, ReverifyPlan};
use urzua_core::rules;

use super::fix_conflicts::read_for_edit;
use super::fix_from_commit::{pin_proposed, Staged};
use super::fix_pin::{first_pin_categories, hash_now, PinEntryReport, PinOutcome, Write};

/// `--add LOCATOR [--item N]`.
#[derive(Clone, Copy)]
pub(crate) struct Add<'a> {
    pub locator: &'a str,
    pub item: Option<usize>,
}

/// The locator `--add` names, with its category.
struct Named {
    category: String,
    locator: Locator,
}

impl Named {
    fn parse(text: &str, config: &Config) -> Result<Named, String> {
        let categories = first_pin_categories(config);
        let (category, spelling) = text
            .trim()
            .split_once(':')
            .filter(|(c, _)| categories.iter().any(|k| k == c))
            .ok_or_else(|| {
                format!(
                    "--add takes a locator with its category, one of {}: `code:src/a.rs#f`",
                    categories.join(", ")
                )
            })?;
        let locator =
            parse_locator(spelling).map_err(|e| format!("'{spelling}' is not a locator: {e}"))?;
        if locator.anchor.is_some() {
            return Err(format!(
                "name the locator without a pin, which is hashed now: '{category}:{}'",
                locator.spelling
            ));
        }
        Ok(Named {
            category: category.to_string(),
            locator,
        })
    }

    fn entry(&self) -> String {
        format!("{}:{}", self.category, self.locator.spelling)
    }
}

/// The text `--add` writes to: the evidence field, or item `n`'s clause.
fn evidence_at(record: &Record, config: &Config, item: Option<usize>) -> String {
    let found = match item {
        None => record.header.get(rules::relation_field_name(
            config,
            &record.record_type,
            RelationRole::EmbodimentLocator,
        )),
        Some(n) => record
            .items
            .iter()
            .flat_map(|i| &i.items)
            .find(|i| i.n == n)
            .and_then(|i| i.evidence.as_ref())
            .map(|c| c.text.as_str()),
    };
    found.unwrap_or_default().to_string()
}

/// How the text at `item` already cites `named`, as it spells it: its pin, or
/// `None` for one without.
fn cited(
    record: &Record,
    config: &Config,
    item: Option<usize>,
    named: &Named,
) -> Option<(String, Option<String>)> {
    locator::realized_by_evidence(&evidence_at(record, config, item), &config.embodiment)
        .into_iter()
        .filter(|e| e.category == named.category)
        .filter_map(|e| e.parsed.ok())
        .find(|l| l.display() == named.locator.display())
        .map(|l| {
            let pin = match &l.anchor {
                Some(locator::Anchor::Pin(h)) => Some(h.clone()),
                _ => None,
            };
            (format!("{}:{}", named.category, l.spelling), pin)
        })
}

/// `content` with the locator in it and its first pin planned, and whether it
/// was added (`false` for one pinned where it stands).
fn stage(
    content: &str,
    record: &Record,
    config: &Config,
    read: &dyn Fn(&Locator) -> PinRead,
    (named, item): (&Named, Option<usize>),
) -> Result<(Staged, bool), String> {
    let now = crate::discovery::parse_prospective_record(config, &record.path, content)?;
    let (text, entry, added) = match cited(&now, config, item, named) {
        Some((entry, Some(_))) => {
            return Err(format!(
                "the record already cites '{entry}' with a pin; move a stale pin with `urzua fix --rebaseline`, or take a hand-typed `@sha256:` off it first"
            ))
        }
        Some((entry, None)) => (content.to_string(), entry, false),
        None => {
            let entry = named.entry();
            let text = match item {
                None => {
                    let form = RecordForm::of(config, &record.record_type);
                    let field = rules::relation_field_name(
                        config,
                        &record.record_type,
                        RelationRole::EmbodimentLocator,
                    );
                    add_locators(content, &form, field, std::slice::from_ref(&entry))?
                }
                Some(n) => {
                    let (decl, items) = rules::items_decl(config, &record.record_type)
                        .zip(now.items.as_ref())
                        .ok_or("--item: the record's type declares no Done-means items")?;
                    add_to_item(content, items, &decl, n, &entry)?
                }
            };
            let after = crate::discovery::parse_prospective_record(config, &record.path, &text)?;
            if cited(&after, config, item, named).is_none() {
                return Err(format!(
                    "'{entry}' could not be added to the record's evidence; add it by hand"
                ));
            }
            (text, entry, true)
        }
    };
    let staged = pin_proposed(text, record, &[entry], config, read)?;
    Ok((staged, added))
}

pub(super) fn add(
    record: &Record,
    (config, repo_root): (&Config, &Path),
    read: &dyn Fn(&Locator) -> PinRead,
    add: Add<'_>,
    write: Option<&Write<'_>>,
) -> PinOutcome {
    let named = Named::parse(add.locator, config)?;
    hash_now(&named.locator, read)?;
    let content = read_for_edit(repo_root, &record.path)?;
    let at = (&named, add.item);
    let (staged, added) = stage(&content, record, config, read, at)?;
    if let Some(w) = write {
        let form = RecordForm::of(config, &record.record_type);
        w.apply(record, |text, (today, att, reason)| {
            let (s, _) = stage(text, record, config, read, at)?;
            let plan = ReverifyPlan {
                review: &s.review,
                pins: &s.pins,
                repins: &[],
                renewal: None,
            };
            apply_reverify(&s.text, &plan, today, att, reason, &form)
        })?;
    }
    Ok(Some(PinEntryReport {
        record: record.path.clone(),
        action: if added { "add-and-pin" } else { "pin" },
        pins: staged
            .pins
            .iter()
            .map(|p| format!("{}:{}@sha256:{}", p.category, p.display, p.hash))
            .collect(),
        added: if added {
            vec![named.entry()]
        } else {
            Vec::new()
        },
        not_pinned: Vec::new(),
        creates_revision_log: false,
        still_cited_by_items: Vec::new(),
    }))
}

/// Where `record` cites `name` (`path`, or with its tier) without a pin: the
/// entry as `--add` takes it, and the item that holds it.
fn unpinned(record: &Record, config: &Config, name: &str) -> Option<(String, Option<usize>)> {
    let items = record
        .items
        .iter()
        .flat_map(|i| &i.items)
        .map(|i| Some(i.n));
    std::iter::once(None).chain(items).find_map(|item| {
        locator::realized_by_evidence(&evidence_at(record, config, item), &config.embodiment)
            .into_iter()
            .find_map(|e| {
                let l = e.parsed.ok().filter(|l| l.anchor.is_none())?;
                let entry = format!("{}:{}", e.category, l.display());
                (name == entry || name == l.display()).then_some((entry, item))
            })
    })
}

/// For a `--replace` or `--remove` whose locator the record cites without a
/// pin: what to do first, and the command when there is one.
pub(super) fn pin_first(
    record: &Record,
    config: &Config,
    name: &str,
    replacing: bool,
) -> Option<(String, Option<NextAction>)> {
    let (entry, item) = unpinned(record, config, name)?;
    if !replacing {
        return Some((
            format!("the record cites '{entry}' without a pin, so no row is needed: take it out by editing the record"),
            None,
        ));
    }
    let number = item.map(|n| n.to_string());
    let mut prefix = vec!["urzua", "fix", "--pin", "--add", entry.as_str()];
    prefix.extend(number.iter().flat_map(|n| ["--item", n.as_str()]));
    let next = attested_apply(
        &prefix,
        &[record.path.display().to_string()],
        PIN_REASON,
        "why the pinned code or test carries the record's claim, one line without '|'",
        "pins the locator where it stands; then run the --replace again".to_string(),
    );
    Some((
        format!("the record cites '{entry}' without a pin, and only a pin is moved: pin it first with the command in `next_action`, then run this again"),
        Some(next),
    ))
}
