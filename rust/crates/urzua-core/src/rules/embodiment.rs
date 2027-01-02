use super::*;
use crate::embodiment_model::{EmbodimentDecl, Evidence};
use crate::placeholders::{NAME, PIN_REASON, REPIN_REASON};

/// A record's `Realized-by` field, categorized (ADR-0018's MVP scope --
/// flat lists, not RFC-0005's full claim graph). `spec:`/`code:`/
/// `test:`/`record:` prefixes, and every other prefix under `other` by name: a
/// category `embodiment.tiers` declares is evidence (`MILE-405`), any other is
/// `embodiment.locator-exists`' finding and lifts no tier.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct RealizedBy {
    pub(crate) spec: Vec<String>,
    pub(crate) code: Vec<String>,
    pub(crate) test: Vec<String>,
    pub(crate) record: Vec<String>,
    pub(crate) other: std::collections::BTreeMap<String, Vec<String>>,
}

impl RealizedBy {
    fn push(&mut self, category: &str, locator: String) {
        match category {
            "spec" => self.spec.push(locator),
            "code" => self.code.push(locator),
            "test" => self.test.push(locator),
            "record" => self.record.push(locator),
            other => self
                .other
                .entry(other.to_string())
                .or_default()
                .push(locator),
        }
    }
}

/// Lexical normalization of a locator path: drops `.` segments and empty
/// ones (`//`), and resolves `x/..`. `./src/b.rs` and `src/../src/b.rs` name
/// the tracked file `src/b.rs`, which git's own pathspec resolution (drift
/// detection) already treated as the same path; membership against the
/// tracked set (`embodiment.locator-exists`) must too. Applied once, in
/// [`parse_realized_by`], so every rule reading a locator agrees. A leading
/// `..` is kept (it escapes the repository and matches nothing); an empty
/// locator stays empty so the rule can report it.
pub fn normalize_locator(raw: &str) -> String {
    let raw = raw.trim();
    // An absolute locator is never a repository path; keep it as written so
    // it cannot normalize into a tracked relative one.
    if raw.starts_with('/') {
        return raw.to_string();
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in raw.split('/') {
        match seg {
            "" | "." => {}
            ".." if parts.last().is_some_and(|l| *l != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() && !raw.is_empty() {
        return ".".to_string();
    }
    parts.join("/")
}

/// A locator that parses is its normalised path; one that does not stays as
/// written, normalised, so every reader still has a path to name.
pub(crate) fn parse_realized_by(value: &str) -> RealizedBy {
    let mut result = RealizedBy::default();
    for (prefix, locator) in crate::locator::realized_by_entries(value) {
        let locator = match crate::locator::parse_locator(locator) {
            Ok(l) => l.path,
            Err(_) => normalize_locator(locator),
        };
        result.push(prefix, locator);
    }
    result
}

/// Every locator path of a category `embodiment` knows, flattened -- what a
/// caller needs to walk each one's git history for drift detection
/// (ADR-0032). Order isn't meaningful; only membership is.
pub fn realized_by_locator_paths(value: &str, embodiment: &EmbodimentDecl) -> Vec<String> {
    let parsed = parse_realized_by(value);
    let declared = parsed
        .other
        .into_iter()
        .filter(|(category, _)| embodiment.knows_category(category))
        .flat_map(|(_, paths)| paths);
    parsed
        .spec
        .into_iter()
        .chain(parsed.code)
        .chain(parsed.test)
        .chain(parsed.record)
        .chain(declared)
        .collect()
}

/// ADR-0018's tier computation: the highest tier with a non-empty category.
/// The declared vocabulary (`MILE-144`, `Config::embodiment`) names the tiers
/// and their order; by default `test` outranks `code` outranks `spec` -- a
/// claim verified by a test is stronger evidence than a claim only pointed at
/// by a spec. `drifted` (ADR-0032) overrides every tier unconditionally -- the
/// drift state is an alarm reachable from any other state, not just another
/// tier to rank against the others.
/// `back_pointed` (`MILE-128`): a source comment cites the record, which is
/// code-tier evidence -- it lifts a lower tier to the code tier, and never
/// outranks a `test` locator or drift.
/// `test_pointed` (`MILE-146`): a test-class file cites it with `Verifies:`,
/// which is test-tier evidence, equal to a `test` locator.
pub(crate) fn compute_embodiment<'a>(
    decl: &'a EmbodimentDecl,
    realized_by: &RealizedBy,
    drifted: bool,
    back_pointed: bool,
    test_pointed: bool,
) -> &'a str {
    decl.state_for(drifted, |evidence| match evidence {
        Evidence::Test => !realized_by.test.is_empty() || test_pointed,
        Evidence::Code => !realized_by.code.is_empty() || back_pointed,
        Evidence::Spec => !realized_by.spec.is_empty(),
        Evidence::Record => !realized_by.record.is_empty(),
        Evidence::Declared(name) => realized_by.other.get(name).is_some_and(|l| !l.is_empty()),
    })
}

/// [`parse_realized_by`] over only the locators that resolve: each entry is held
/// to [`locator_defect`], the test `embodiment.locator-exists` applies, so a
/// locator naming a file that is not there is no evidence. Returns the
/// resolving ones and the paths that were left out. A tier computed from the
/// first never rests on a file that does not exist.
pub(crate) fn resolving_realized_by(
    value: &str,
    field: &str,
    env: &LocatorEnv<'_>,
) -> (RealizedBy, Vec<String>) {
    let mut result = RealizedBy::default();
    let mut unresolved = Vec::new();
    for entry in crate::locator::realized_by_locators(value) {
        let path = match &entry.parsed {
            Ok(l) => l.path.clone(),
            Err(_) => normalize_locator(&entry.raw),
        };
        if locator_defect(&entry, field, env).is_some() {
            unresolved.push(path);
            continue;
        }
        result.push(&entry.category, path);
    }
    (result, unresolved)
}

/// `embodiment.pin-stale`: a record whose `@sha256` pinned evidence no longer
/// hashes to its pin. Judged on every record that carries evidence, not only
/// those that state an `Embodiment`, so a bug or a milestone that names code or a
/// test is held to its pin as an ADR is. A pin on a file that cannot be read is
/// not a confirmed mismatch (`embodiment.locator-exists` reports it). One finding
/// per record, naming each stale pin; its action lists the re-pin, and the
/// message gives the apply form that attests it.
pub fn embodiment_pin_stale(scan: &StalePinScan) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_EMBODIMENT_PIN_STALE;
    let Some(population) = scan.population else {
        return not_applicable(RULE_ID);
    };
    let findings = scan
        .found
        .iter()
        .map(|rebaseline| {
            let pins: Vec<String> = rebaseline
                .pins
                .iter()
                .map(|p| {
                    format!(
                        "{} (pinned {}, now {})",
                        p.locator,
                        &p.recorded_hash[..p.recorded_hash.len().min(12)],
                        &p.current_hash[..p.current_hash.len().min(12)]
                    )
                })
                .collect();
            Finding::new(
                RULE_ID,
                FindingSeverity::Warning,
                rebaseline.record.clone(),
                ActionSource::new("pin-stale").argv([
                    "urzua",
                    "fix",
                    "--rebaseline",
                    "--ids",
                    &rebaseline.record.display().to_string(),
                ]),
                format!(
                    "{} pinned evidence changed since it was pinned: {}; read the diff of each pinned file, then re-pin with `urzua fix --rebaseline --apply --ids {} --actor agent --reason \"{REPIN_REASON}\"` (`--actor human` when a person runs it; `--by {NAME}` when no git or gh identity is configured)",
                    rebaseline.pins.len(),
                    pins.join(", "),
                    rebaseline.record.display()
                ),
            )
        })
        .collect();
    (
        RuleExecution::ran(RULE_ID, population, scan.examined.clone()),
        findings,
    )
}

/// The field name `record`'s own type uses for `role` (`RFC-42`/`ADR-61`),
/// or the role's pre-`RFC-42` default if the type isn't configured at all.
pub fn relation_field_name<'a>(
    config: &'a Config,
    record_type: &str,
    role: crate::config::RelationRole,
) -> &'a str {
    config
        .record_types
        .get(record_type)
        .map(|t| t.relation_field(role))
        .unwrap_or_else(|| role.default_field_name())
}

// Implements: ADR-74 (every scope failure is reported here, never passed)
/// A `Realized-by` locator that does not point at anything: a path that is
/// not in the working tree, an empty one, one that does not parse, or a scope
/// that does not resolve in the file (`ADR-74` point 6).
///
/// `Embodiment` is computed from these paths, so a locator naming nothing lets
/// a record claim verified work against a file that is not there -- and the
/// claim reads as stronger than `Not started`, not weaker.
///
/// A directory or glob locator is a locator when the repository accepts that
/// kind (`locator_kinds`) and it matches at least one tracked file that is
/// present; a pin on one needs `pinnable` to allow it (`BUG-176`).
///
/// `tracked`, `present`, `read` and `untracked_on_disk` are supplied by the caller: this
/// crate does not touch the filesystem. `read` returns a file's text for a
/// scope to resolve in. `untracked_on_disk` is true for a path that exists but
/// that git does not track, which is its own variant (`BUG-13`) because the
/// repair is to track the file, not to correct the locator.
#[cfg(test)]
pub(crate) fn embodiment_locator_exists(
    records: &[Record],
    config: &Config,
    tracked: &[PathBuf],
    present: &dyn Fn(&str) -> bool,
    read: &dyn Fn(&str) -> crate::locator::SharedText,
    untracked_on_disk: &dyn Fn(&str) -> bool,
) -> (RuleExecution, Vec<Finding>) {
    embodiment_locator_exists_on(
        records,
        config,
        tracked,
        present,
        read,
        untracked_on_disk,
        ("", WORKING_TREE),
    )
}

/// `embodiment.locator-exists` as of `today` (empty when the caller has none):
/// a waived item is excused only while its waiver has not expired. `tree` is
/// where the paths are, as a finding names it.
pub fn embodiment_locator_exists_on(
    records: &[Record],
    config: &Config,
    tracked: &[PathBuf],
    present: &dyn Fn(&str) -> bool,
    read: &dyn Fn(&str) -> crate::locator::SharedText,
    untracked_on_disk: &dyn Fn(&str) -> bool,
    (today, tree): (&str, &str),
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_EMBODIMENT_LOCATOR_EXISTS;
    let mut findings = Vec::new();
    let env = LocatorEnv {
        config,
        opts: config.rule_opts(RULE_ID),
        tracked,
        present,
        read,
        untracked_on_disk,
        tree,
        records,
    };

    // One candidate per declared slot, not per locator: the population is the
    // rule's input, not its work count.
    let slots = declared_slots_for_roles(
        records,
        config,
        &[crate::config::RelationRole::EmbodimentLocator],
    );

    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |record| *record,
        |record| locator_exists_for_record(record, config, &env, today, &mut findings),
    );

    (
        RuleExecution::ran(RULE_ID, population, examined_records),
        findings,
    )
}

/// The valid Done-means item evidence clauses of `record` (`ADR-96`), each with
/// whether its item is excused: it carries a waiver that has not expired.
fn item_evidence_clauses<'r>(
    record: &'r Record,
    today: &str,
) -> Vec<(&'r crate::done_items::Clause, bool)> {
    record
        .items
        .iter()
        .flat_map(|i| i.items.iter())
        .filter_map(|i| {
            i.evidence
                .as_ref()
                .map(|c| (c, i.waiver.as_ref().is_some_and(|w| !w.is_expired(today))))
        })
        .filter(|(c, _)| c.valid)
        .collect()
}

/// One record's `embodiment.locator-exists` findings, pushed onto `findings`.
fn locator_exists_for_record(
    record: &Record,
    config: &Config,
    env: &LocatorEnv<'_>,
    today: &str,
    findings: &mut Vec<Finding>,
) -> Outcome {
    let field = relation_field_name(
        config,
        &record.record_type,
        crate::config::RelationRole::EmbodimentLocator,
    );
    // A Done-means item clause (`ADR-96`) is evidence too, held to the same
    // test; a record with item clauses and no `Realized-by` is still examined.
    let clauses = item_evidence_clauses(record, today);
    let value = match declared_value(record, field) {
        Ok(v) => Some(v),
        Err(Outcome::Absent) if !clauses.is_empty() => None,
        Err(outcome) => return outcome,
    };
    if let Some(value) = value {
        header_locator_findings(record, field, value, env, findings);
    }
    item_locator_findings(record, config, &clauses, env, findings);
    Outcome::Examined
}

/// `message` with the flag that names item `n` to `fix --pin --add`, where the
/// message names that command.
pub(super) fn with_item(variant: &str, message: String, n: usize) -> String {
    if variant == "locator-scope-unpinned" {
        format!("{message}; this is item {n}, so add `--item {n}`")
    } else {
        message
    }
}

/// The listing of the attested first pin, for a scoped locator with no pin:
/// `urzua fix --pin --ids <record>` runs as printed and names the apply form.
fn pin_action(variant: &str, record: &Record) -> Option<ActionSource> {
    (variant == "locator-scope-unpinned").then(|| {
        ActionSource::new("locator-scope-unpinned").argv([
            "urzua",
            "fix",
            "--pin",
            "--ids",
            &record.path.display().to_string(),
        ])
    })
}

/// The findings on the `Realized-by`-style header field.
fn header_locator_findings(
    record: &Record,
    field: &str,
    value: &str,
    env: &LocatorEnv<'_>,
    findings: &mut Vec<Finding>,
) {
    use crate::locator;
    let mut report = |variant: &'static str, message: String| {
        findings.push(Finding::new(
            RULE_EMBODIMENT_LOCATOR_EXISTS,
            FindingSeverity::Error,
            record.path.clone(),
            pin_action(variant, record).unwrap_or_else(|| ActionSource::new(variant).field(field)),
            message,
        ));
    };
    // Text the splitter drops is evidence that does not exist; say so.
    if let Some(lead) = locator::realized_by_unrecognised(value) {
        report(
            "locator-malformed",
            format!(
                "{field} holds '{lead}', which is not a recognised entry and counts as no evidence (grammar: {})",
                locator::GRAMMAR
            ),
        );
    }
    for entry in locator::realized_by_locators(value) {
        if let Some((variant, message)) = locator_defect(&entry, field, env) {
            report(variant, message);
        }
    }
}

/// The findings on the record's Done-means item clauses; an excused (waived,
/// unexpired) item is not examined.
fn item_locator_findings(
    record: &Record,
    config: &Config,
    clauses: &[(&crate::done_items::Clause, bool)],
    env: &LocatorEnv<'_>,
    findings: &mut Vec<Finding>,
) {
    let section = if clauses.is_empty() {
        String::new()
    } else {
        items_section(config, &record.record_type)
    };
    for (clause, waived) in clauses {
        // A waived item's evidence may not exist yet: the waiver holds while it
        // does not resolve (`ADR-96`), so it is not a defect.
        if *waived {
            continue;
        }
        let place = format!("a {section} item (line {})", clause.line);
        for entry in crate::locator::realized_by_locators(&clause.text) {
            if let Some((variant, message)) = locator_defect(&entry, &place, env) {
                let items = record.items.iter().flat_map(|i| &i.items);
                let item = items
                    .filter(|i| i.evidence.as_ref() == Some(*clause))
                    .map(|i| i.n)
                    .next();
                let message = match item {
                    Some(n) => with_item(variant, message, n),
                    None => message,
                };
                findings.push(
                    Finding::new(
                        RULE_EMBODIMENT_LOCATOR_EXISTS,
                        FindingSeverity::Error,
                        record.path.clone(),
                        pin_action(variant, record).unwrap_or_else(|| {
                            ActionSource::new("item-locator-defect")
                                .section(section.clone())
                                .line(clause.line)
                        }),
                        message,
                    )
                    .at(clause.line),
                );
            }
        }
    }
}

/// What a locator is checked against: the tracked files, the working tree and
/// the repository's declared `locator_kinds` and `pinnable` (`BUG-176`). Core
/// touches no filesystem; the caller supplies each lookup.
pub struct LocatorEnv<'a> {
    pub config: &'a Config,
    pub opts: LocatorExistsOpts,
    pub tracked: &'a [PathBuf],
    pub present: &'a dyn Fn(&str) -> bool,
    pub read: &'a dyn Fn(&str) -> crate::locator::SharedText,
    pub untracked_on_disk: &'a dyn Fn(&str) -> bool,
    /// Where the paths are, as a finding names it ([`WORKING_TREE`] or a commit).
    pub tree: &'a str,
    /// The records, for a Done-means item whose kind asks that the records it
    /// cites have reached a `success` status (`ADR-96`, amendment of
    /// 2026-11-07). Empty where nothing is judged against a cited record.
    pub records: &'a [Record],
}

impl<'a> LocatorEnv<'a> {
    /// Runs `f` over a working tree with no file in it: for a caller with no
    /// filesystem (a unit test, a property test).
    #[cfg(test)]
    pub(crate) fn without_files<R>(config: &'a Config, f: impl FnOnce(&LocatorEnv<'_>) -> R) -> R {
        let present = |_: &str| false;
        let env = LocatorEnv {
            config,
            opts: config.rule_opts(RULE_EMBODIMENT_LOCATOR_EXISTS),
            tracked: &[],
            present: &present,
            read: &crate::locator::no_file_text,
            untracked_on_disk: &present,
            tree: WORKING_TREE,
            records: &[],
        };
        f(&env)
    }
}

/// Why one `Realized-by`-grammar locator does not point at anything: the
/// finding variant and message `embodiment.locator-exists` reports, or `None`
/// when it resolves. `field` names the place it was written, for the message.
/// Shared with the Done-means items (`ADR-96`), whose locators are held to the
/// same test.
pub(crate) fn locator_defect(
    entry: &crate::locator::LocatorEntry,
    field: &str,
    env: &LocatorEnv<'_>,
) -> Option<LocatorDefect> {
    category_defect(entry, field, env)
        .or_else(|| file_locator_defect(entry, field, env))
        .or_else(|| record_locator_defect(entry, field, env))
}

/// A locator whose prefix neither a built-in category nor a tier of the
/// `embodiment` declaration names: it counts as no evidence, and is said so
/// rather than dropped (`MILE-405`, `SPEC-1`).
fn category_defect(
    entry: &crate::locator::LocatorEntry,
    field: &str,
    env: &LocatorEnv<'_>,
) -> Option<LocatorDefect> {
    let embodiment = &env.config.embodiment;
    if embodiment.knows_category(&entry.category) {
        return None;
    }
    let known: Vec<&str> = crate::locator::CATEGORIES
        .iter()
        .copied()
        .chain(embodiment.declared_categories())
        .collect();
    Some((
        "locator-category-unknown",
        format!(
            "{field} cites '{}:{}', but no category is named '{}' (known: {}); it counts as no evidence: correct the prefix, or declare the category as a tier's `evidence` under `embodiment.tiers`",
            entry.category,
            entry.raw,
            entry.category,
            known.join(", ")
        ),
    ))
}

/// A `record:` locator names a record of a declared type, in a Done-means item
/// and in a `Realized-by` header alike. `None` for any other category.
pub(crate) fn record_locator_defect(
    entry: &crate::locator::LocatorEntry,
    field: &str,
    env: &LocatorEnv<'_>,
) -> Option<LocatorDefect> {
    if entry.category != "record" {
        return None;
    }
    let path = match &entry.parsed {
        Ok(l) => l.path.clone(),
        Err(_) => normalize_locator(&entry.raw),
    };
    let is_record = env.records.iter().any(|r| r.path == Path::new(&path));
    (!is_record).then(|| {
        (
            "locator-missing",
            format!("{field} names '{path}' under `record:`, which is not a record of any declared type"),
        )
    })
}

pub(crate) fn file_locator_defect(
    entry: &crate::locator::LocatorEntry,
    field: &str,
    env: &LocatorEnv<'_>,
) -> Option<LocatorDefect> {
    use crate::locator;
    let l = match &entry.parsed {
        Ok(l) => l,
        Err(e) => {
            return Some((
                "locator-malformed",
                format!(
                    "{field} names '{}', which does not parse: {e} (grammar: {})",
                    entry.raw,
                    locator::GRAMMAR
                ),
            ));
        }
    };
    // An empty locator joins to the repository root, which exists --
    // so it would pass while still computing to `Implemented`.
    if l.path.trim().is_empty() {
        return Some(("locator-empty", format!("{field} has an empty locator")));
    }
    let (kind, matched_any) = match locator_kind(l, field, env) {
        Ok(found) => found,
        Err(defect) => return Some(defect),
    };
    locator_kind_defect(l, field, env, kind, matched_any)
        .or_else(|| locator_scope_defect(&entry.category, l, field, env, kind))
}

/// The finding variant and message of a locator that points at nothing.
pub(crate) type LocatorDefect = (&'static str, String);

/// The kind of file set a locator's path names, and whether any tracked file
/// matched it, or why the path points at nothing in the working tree.
fn locator_kind(
    l: &crate::locator::Locator,
    field: &str,
    env: &LocatorEnv<'_>,
) -> Result<(crate::config::LocatorKind, bool), LocatorDefect> {
    use crate::locator;
    let matched = locator::match_locator_files(&l.path, env.tracked, env.present).map_err(|e| {
        (
            "locator-malformed",
            format!(
                "{field} names '{}', whose glob {e} (grammar: {})",
                l.path,
                locator::GRAMMAR
            ),
        )
    })?;
    let Some(kind) = matched.kind else {
        // A `#` that did not parse as a scope stayed in the path: it
        // is a malformed scope, not a file missing from the tree.
        return Err(if l.path.contains('#') {
            ("locator-malformed", format!(
                    "{field} names '{}', whose text after `#` is not a scope and which is not a file in {} (grammar: {})",
                    l.path,
                    env.tree,
                    locator::GRAMMAR
                ))
        } else if (env.untracked_on_disk)(&l.path) {
            (
                "locator-untracked",
                format!(
                    "{field} names '{}', which exists on disk but is not tracked by git",
                    l.path
                ),
            )
        } else {
            (
                "locator-missing",
                format!("{field} names '{}', which is not in {}", l.path, env.tree),
            )
        });
    };
    Ok((kind, !matched.files.is_empty()))
}

/// BUG-176: which kinds are legal, and which can be pinned, is config; and a
/// glob has to match something, and an anchor has to be a pin.
fn locator_kind_defect(
    l: &crate::locator::Locator,
    field: &str,
    env: &LocatorEnv<'_>,
    kind: crate::config::LocatorKind,
    matched_any: bool,
) -> Option<LocatorDefect> {
    use crate::config::LocatorKind;
    use crate::locator::{Anchor, ScopeError};
    const RULE_ID: &str = RULE_EMBODIMENT_LOCATOR_EXISTS;
    let opts = &env.opts;
    if !opts.locator_kinds.contains(&kind) {
        return Some((
            "locator-kind-undeclared",
            format!(
                "{field} names '{}', a {kind} locator, and `{RULE_ID}` does not accept that kind: add `{kind}` to its `locator_kinds` option, or name a file",
                l.path
            ),
        ));
    }
    if kind != LocatorKind::File && !matched_any {
        return Some((
            "locator-missing",
            format!(
                "{field} names '{}', a glob that matches no tracked file in {}",
                l.path, env.tree
            ),
        ));
    }
    if matches!(l.anchor, Some(Anchor::Commit(_))) {
        return Some((
            "locator-commit-anchor",
            format!(
                "{field} names '{}': {}",
                l.display(),
                ScopeError::CommitAnchor
            ),
        ));
    }
    if matches!(l.anchor, Some(Anchor::Pin(_))) && !opts.pinnable.contains(&kind) {
        return Some((
            "locator-kind-unpinnable",
            format!(
                "{field} names '{}' with a pin, and `{RULE_ID}` does not allow a {kind} locator to be pinned: add `{kind}` to its `pinnable` option, or remove the pin",
                l.display()
            ),
        ));
    }
    None
}

/// A locator's `#scope` has to resolve in the file it names, and be pinned.
fn locator_scope_defect(
    category: &str,
    l: &crate::locator::Locator,
    field: &str,
    env: &LocatorEnv<'_>,
    kind: crate::config::LocatorKind,
) -> Option<LocatorDefect> {
    use crate::config::LocatorKind;
    use crate::locator::{self, FileText, ScopeError};
    let scope = l.scope.as_ref()?;
    if kind != LocatorKind::File {
        return Some((
            "locator-scope-unresolved",
            format!(
                "{field} names '{}', whose scope does not resolve: {}",
                l.display(),
                ScopeError::Unsupported(format!(
                    "a scope applies to one file, and this locator names a {kind}"
                ))
            ),
        ));
    }
    let resolved = match &*(env.read)(&l.path) {
        FileText::Text(text) => locator::select_resolver(&env.config.locator_resolvers, &l.path)
            .and_then(|resolver| locator::resolve_scope_in(text, resolver, scope)),
        FileText::NotUtf8 => Err(ScopeError::NotUtf8),
        FileText::Missing => Err(ScopeError::NotFound(
            "the file could not be read".to_string(),
        )),
    };
    match resolved {
        Err(e) => Some(("locator-scope-unresolved", format!(
            "{field} names '{}', whose scope does not resolve: {e}",
            l.display()
        ))),
        Ok(_) if l.anchor.is_none() => Some(("locator-scope-unpinned", format!(
            "{field} names '{}': scope given without a pin; drift is judged on the whole file (`urzua fix --pin --apply --ids <record> --add '{category}:{}' --actor agent --reason \"{PIN_REASON}\"` pins it where it stands, or, where an edit that carries it was refused, adds it to the record as it is on disk and pins it; a status that rests on it is a second edit)",
            l.display(),
            l.display()
        ))),
        Ok(_) => None,
    }
}

/// Rule (ADR-0018/ADR-0032): a record's stated `Embodiment` must agree with
/// what its own `Realized-by` locators compute to, including drift -- a
/// locator that changed, per git history, since the `Realized-by` line was
/// last touched. Both `Embodiment` and `Realized-by` have to be present --
/// a record with no `Realized-by` at all is eligible and unexamined on a
/// corpus that hasn't adopted the field, not a defect in the rule. `drifted` is
/// precomputed by the caller (git history is I/O, this function isn't --
/// same shape as `full_text` elsewhere in this module); so is `back_pointed`,
/// the records source comments cite at each tier (`MILE-128`, `MILE-146`),
/// from [`back_pointer_evidence`]. A record with no `Realized-by` field that
/// a back-pointer cites is judged on that evidence alone (`MILE-149`); one
/// with neither is judged only when it states `Verified` or `Implemented`, a
/// claim with no evidence (`MILE-161`), and otherwise unexamined. `claim_age_days` (`MILE-129`) is each record's
/// days since its `Realized-by` line was last touched, computed by the caller
/// and read only while `claim_max_age_days` is set: a claim older than that
/// draws a warning in addition to any disagreement. `fresh_drift` (`MILE-129`)
/// holds the records whose only drift is inside `drift_grace_days`: they
/// compute to their tier, and a stated `Drift detected` is accepted too.
pub fn embodiment_consistency(
    records: &[Record],
    config: &Config,
    drifted: &HashSet<PathBuf>,
    fresh_drift: &HashSet<PathBuf>,
    back_pointed: &BackPointerEvidence,
    claim_age_days: &HashMap<PathBuf, u64>,
) -> (RuleExecution, Vec<Finding>) {
    embodiment_consistency_at(
        records,
        config,
        (drifted, fresh_drift, &HashSet::new()),
        back_pointed,
        claim_age_days,
        i64::MAX,
    )
}

/// [`embodiment_consistency`] as of `now_unix`, the clock a last-audit date is
/// judged against: a date after it is reported and ignored. `stale_pinned`
/// names the records whose pinned evidence changed (`embodiment.pin-stale`'s
/// scan): their drift is answered by a re-pin.
pub fn embodiment_consistency_at(
    records: &[Record],
    config: &Config,
    (drifted, fresh_drift, stale_pinned): (&HashSet<PathBuf>, &HashSet<PathBuf>, &HashSet<PathBuf>),
    back_pointed: &BackPointerEvidence,
    claim_age_days: &HashMap<PathBuf, u64>,
    now_unix: i64,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_EMBODIMENT_CONSISTENCY;
    let mut findings = Vec::new();
    let judge = ConsistencyJudge {
        config,
        stale_pinned,
        drifted,
        fresh_drift,
        back_pointed,
        claim_age_days,
        max_age: config.rules.get(RULE_ID).and_then(|s| s.claim_max_age_days),
        sticky: sticky_states(config),
        audit_field: config
            .rules
            .get(RULE_ID)
            .and_then(|s| s.drift_audit_field.as_deref())
            .map(str::trim),
        now_unix,
    };

    // The candidate is the *pair*: the rule needs both fields, so a record
    // carrying only one of them is handed to the rule and reaches no verdict.
    // Treating each field as its own slot would make that state unreportable.
    let slots = declared_slots_for_roles(
        records,
        config,
        &[
            crate::config::RelationRole::EmbodimentState,
            crate::config::RelationRole::EmbodimentLocator,
        ],
    );

    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |record| *record,
        |record| judge.judge(record, &mut findings),
    );

    (
        RuleExecution::ran(RULE_ID, population, examined_records),
        findings,
    )
}

/// Which of the records `drift_grace_days` holds back would become a finding
/// the day the window ends. Each is judged by the rule's own [`ConsistencyJudge`]
/// as if its drift were already reported (in `drifted`, none held back), so the
/// answer is the rule's own: a record whose type declares no `Embodiment`, one
/// stating no `Embodiment`, a sticky state, or a stated drift state that already
/// agrees yields no finding and is left out. The age and audit-date options are
/// off here: only a disagreement counts.
pub fn held_back_drift_that_would_report(
    records: &[Record],
    config: &Config,
    held_back: &HashSet<PathBuf>,
    back_pointed: &BackPointerEvidence,
) -> HashSet<PathBuf> {
    let none_held = HashSet::new();
    let no_ages = HashMap::new();
    let none_stale = HashSet::new();
    let judge = ConsistencyJudge {
        config,
        stale_pinned: &none_stale,
        drifted: held_back,
        fresh_drift: &none_held,
        back_pointed,
        claim_age_days: &no_ages,
        max_age: None,
        sticky: sticky_states(config),
        audit_field: None,
        now_unix: i64::MAX,
    };
    declared_slots_for_roles(
        records,
        config,
        &[
            crate::config::RelationRole::EmbodimentState,
            crate::config::RelationRole::EmbodimentLocator,
        ],
    )
    .into_iter()
    .filter(|record| held_back.contains(&record.path))
    .filter(|record| {
        !config
            .record_types
            .get(&record.record_type)
            .is_some_and(|t| t.has_no_header())
    })
    .filter(|record| {
        let mut findings = Vec::new();
        judge.judge(record, &mut findings);
        !findings.is_empty()
    })
    .map(|record| record.path.clone())
    .collect()
}

/// What `embodiment.consistency` judges every record against: the caller's
/// precomputed history and evidence, and the rule's own options.
struct ConsistencyJudge<'a> {
    config: &'a Config,
    /// Records with a pinned locator that no longer hashes to its pin.
    stale_pinned: &'a HashSet<PathBuf>,
    drifted: &'a HashSet<PathBuf>,
    fresh_drift: &'a HashSet<PathBuf>,
    back_pointed: &'a BackPointerEvidence,
    claim_age_days: &'a HashMap<PathBuf, u64>,
    max_age: Option<u32>,
    sticky: HashSet<&'a str>,
    audit_field: Option<&'a str>,
    /// The clock a last-audit date is judged against.
    now_unix: i64,
}

impl ConsistencyJudge<'_> {
    fn judge(&self, record: &Record, findings: &mut Vec<Finding>) -> Outcome {
        let config = self.config;
        let state_field = relation_field_name(
            config,
            &record.record_type,
            crate::config::RelationRole::EmbodimentState,
        );
        let locator_field = relation_field_name(
            config,
            &record.record_type,
            crate::config::RelationRole::EmbodimentLocator,
        );
        let stated = match declared_value(record, state_field) {
            Ok(v) => v,
            Err(outcome) => return outcome,
        };
        // A sticky state is a human's, and no evidence can reproduce it
        // (`MILE-148`): examined, and neither disagreement nor age applies.
        if self.sticky.contains(stated.trim()) {
            return Outcome::Examined;
        }
        findings.extend(self.audit_date_finding(record));
        let cited_by_code = self.back_pointed.code.contains(&record.path);
        let cited_by_test = self.back_pointed.test.contains(&record.path);
        // A missing `Realized-by` is judged when a back-pointer cites the
        // record (`MILE-149`), or when the record states a tier that no
        // evidence of either kind supports (`MILE-161`); one stating no
        // tier stays unexamined, and an unreadable header is never judged.
        let claims_a_tier = config.embodiment.claims_built(stated.trim());
        let realized_by_value = match evidence_value(record, locator_field) {
            Ok(v) => Some(v),
            Err(Outcome::Absent) if cited_by_code || cited_by_test || claims_a_tier => None,
            Err(outcome) => return outcome,
        };

        let computed = compute_embodiment(
            &config.embodiment,
            &realized_by_value
                .as_deref()
                .map(parse_realized_by)
                .unwrap_or_default(),
            self.drifted.contains(&record.path),
            cited_by_code,
            cited_by_test,
        );
        let evidence = evidence_description(
            locator_field,
            realized_by_value.is_some(),
            cited_by_code,
            cited_by_test,
        );
        // Fresh drift (`drift_grace_days`) only holds back reporting: a
        // record that already says `Drift detected` is right, not wrong.
        let agrees_with_fresh_drift =
            self.fresh_drift.contains(&record.path) && config.embodiment.is_drift(stated.trim());
        if stated.trim() != computed && !agrees_with_fresh_drift {
            let has_evidence = realized_by_value.is_some() || cited_by_code || cited_by_test;
            let drift = DriftCause::of(config, computed, self.stale_pinned.contains(&record.path));
            findings.push(disagreement_finding(
                record,
                state_field,
                (stated.trim(), computed),
                &evidence,
                has_evidence,
                drift,
            ));
        }
        findings.extend(self.claim_age_finding(record, state_field));
        Outcome::Examined
    }

    /// A malformed last-audit date is reported, never ignored: the grace
    /// window falls back to the file's last change for this record
    /// (`MILE-166`).
    fn audit_date_finding(&self, record: &Record) -> Option<Finding> {
        let field = self.audit_field?;
        let value = declared_value(record, field).ok()?;
        let problem = audit_date_at(value, self.now_unix).err()?;
        Some(Finding::new(
            RULE_EMBODIMENT_CONSISTENCY,
            FindingSeverity::Warning,
            record.path.clone(),
            ActionSource::new("last-audit-date-invalid").field(field),
            format!(
                "last-audit field {field} value '{}' {problem}, so drift_grace_days counts from the cited file's last change for this record",
                value.trim()
            ),
        ))
    }

    /// A claim older than `claim_max_age_days` draws a warning in addition to
    /// any disagreement.
    fn claim_age_finding(&self, record: &Record, state_field: &str) -> Option<Finding> {
        let (max, age) = (self.max_age?, self.claim_age_days.get(&record.path)?);
        if *age <= u64::from(max) {
            return None;
        }
        Some(Finding::new(
            RULE_EMBODIMENT_CONSISTENCY,
            FindingSeverity::Warning,
            record.path.clone(),
            ActionSource::new("claim-too-old"),
            format!(
                "stated {state_field} was last verified {age} days ago, longer than the configured claim_max_age_days of {max}"
            ),
        ))
    }
}

/// The stated tier disagrees with what the evidence computes to.
fn disagreement_finding(
    record: &Record,
    state_field: &str,
    (stated, computed): (&str, &str),
    evidence: &str,
    has_evidence: bool,
    drift: DriftCause,
) -> Finding {
    Finding::new(
        RULE_EMBODIMENT_CONSISTENCY,
        FindingSeverity::Warning,
        record.path.clone(),
        match drift {
            _ if !has_evidence => ActionSource::new("embodiment-unevidenced").field(state_field),
            DriftCause::Pin => ActionSource::new("embodiment-drift-pinned").argv([
                "urzua",
                "fix",
                "--rebaseline",
                "--ids",
                &record.path.display().to_string(),
            ]),
            DriftCause::None | DriftCause::History => {
                ActionSource::new("embodiment-drift").argv([
                    "urzua",
                    "fix",
                    "--apply",
                    "--ids",
                    &record.path.display().to_string(),
                    "--actor",
                    "agent",
                ])
            }
        },
        match drift {
            DriftCause::Pin => format!(
                "stated {state_field} '{stated}' disagrees with '{computed}', computed from {evidence}: a pinned file changed since it was pinned, and `urzua fix --apply` does not write '{computed}' over it; read the diff of the pinned file, then re-pin with `urzua fix --rebaseline --apply --ids {} --actor agent --reason \"{REPIN_REASON}\"` (the listing `urzua fix --rebaseline --ids {}` names each pin)",
                record.path.display(),
                record.path.display()
            ),
            DriftCause::None | DriftCause::History => format!(
                "stated {state_field} '{stated}' disagrees with '{computed}', computed from {evidence}"
            ),
        },
    )
}

/// Why a record computes to its drift state, for the action a disagreement
/// offers: a stale `@sha256` pin is re-pinned with a reason, never written over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriftCause {
    None,
    History,
    Pin,
}

impl DriftCause {
    /// The cause for a record that computes to `computed`: `Pin` when it
    /// drifted and one of its pinned locators no longer hashes to its pin
    /// (`stale_pin`), since only a re-pin answers that; drift on an unpinned
    /// locator alone is `History`.
    pub fn of(config: &Config, computed: &str, stale_pin: bool) -> DriftCause {
        if !config.embodiment.is_drift(computed) {
            DriftCause::None
        } else if stale_pin {
            DriftCause::Pin
        } else {
            DriftCause::History
        }
    }
}

/// The `Embodiment` values the repository declares as set by a human and not
/// computable (`MILE-148`): `sticky_states` of `embodiment.consistency`. Empty
/// when the rule or the option is absent, so every stated value is judged.
pub fn sticky_states(config: &Config) -> HashSet<&str> {
    config
        .rules
        .get(RULE_EMBODIMENT_CONSISTENCY)
        .and_then(|s| s.sticky_states.as_deref())
        .unwrap_or_default()
        .iter()
        .map(|s| s.trim())
        .collect()
}

/// What a consistency finding says its computation read: the `Realized-by`
/// field, the back-pointers that cited the record, or both (`MILE-149`).
pub(crate) fn evidence_description(
    locator_field: &str,
    has_locators: bool,
    cited_by_code: bool,
    cited_by_test: bool,
) -> String {
    let mut parts = Vec::new();
    if has_locators {
        parts.push(locator_field.to_string());
    }
    if cited_by_code {
        parts.push("source back-pointers".to_string());
    }
    if cited_by_test {
        parts.push("test back-pointers".to_string());
    }
    if parts.is_empty() {
        return format!(
            "no evidence (the record has no {locator_field} field and no back-pointer cites it)"
        );
    }
    let mut text = parts.join(" and ");
    if !has_locators {
        text.push_str(&format!(" (the record has no {locator_field} field)"));
    }
    text
}

/// Rule (ADR-0018): the same locator cited by more than one record's
/// `Realized-by` is a promotion candidate -- each record would otherwise
/// drift independently on what is really one piece of shared evidence (the
/// ADR-0072/0073/0074 shape RFC-0005 names). Reports only; a human runs the
/// actual promotion into a `claim` record, never this rule.
///
/// With `scope: changed` (`ADR-90`) the rule is a nudge for the moment someone
/// touches a record that shares a locator: a locator is reported only when a
/// record the diff adds or changes cites it, and the finding sits on that
/// changed record. The unchanged citers still count toward "cited by more than
/// one record" and are named in the message, so a changed record is nudged when
/// it joins a shared locator; the unchanged records are counted in the
/// population's `deferred_by_scope` and carry no finding.
pub fn embodiment_locator_promotion_candidate(
    records: &[Record],
    config: &Config,
    scope: Option<&ChangedOnly>,
) -> (RuleExecution, Vec<Finding>) {
    let mut citers = LocatorCiters::default();

    let slots = declared_slots_for_roles(
        records,
        config,
        &[crate::config::RelationRole::EmbodimentLocator],
    );

    // Findings are emitted after the census, not inside it: this rule judges
    // locators across records, so no single candidate is at fault.
    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |record| *record,
        |record| {
            let field = relation_field_name(
                config,
                &record.record_type,
                crate::config::RelationRole::EmbodimentLocator,
            );
            let realized_by_value = match evidence_value(record, field) {
                Ok(v) => v,
                Err(outcome) => return outcome,
            };

            let parsed = parse_realized_by(&realized_by_value);
            for locator in parsed
                .spec
                .iter()
                .chain(parsed.code.iter())
                .chain(parsed.test.iter())
            {
                citers.cite(locator, record, scope);
            }
            // `scope: changed` (`ADR-90`): the slot is eligible and counted as a
            // citer above, and not judged for a record the diff did not change.
            if scope.is_some_and(|s| s.defers(record)) {
                return Outcome::DeferredByScope;
            }
            Outcome::Examined
        },
    );

    (
        RuleExecution::ran(
            RULE_EMBODIMENT_LOCATOR_PROMOTION_CANDIDATE,
            population,
            examined_records,
        ),
        citers.promotion_findings(scope.is_some()),
    )
}

/// Every record citing each locator, and under `scope: changed` the citers
/// that are changed records, per locator.
#[derive(Default)]
struct LocatorCiters {
    all: std::collections::BTreeMap<String, std::collections::BTreeSet<std::path::PathBuf>>,
    changed: std::collections::BTreeMap<String, std::collections::BTreeSet<std::path::PathBuf>>,
}

impl LocatorCiters {
    fn cite(&mut self, locator: &str, record: &Record, scope: Option<&ChangedOnly>) {
        // A BTreeSet, not a Vec: the same record citing one locator
        // under both `code:` and `test:` is still one record, not two
        // independent citers -- cross-record duplication is what needs
        // promotion, not cross-category duplication within one record.
        self.all
            .entry(locator.to_string())
            .or_default()
            .insert(record.path.clone());
        if scope.is_some_and(|s| !s.defers(record)) {
            self.changed
                .entry(locator.to_string())
                .or_default()
                .insert(record.path.clone());
        }
    }

    fn promotion_findings(self, scoped: bool) -> Vec<Finding> {
        let mut findings = Vec::new();
        for (locator, paths) in self.all {
            if paths.len() < 2 {
                continue;
            }
            let names: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
            // Under `scope: changed` (`ADR-90` amendment, point 5) one finding sits on
            // each changed citer, so `check <path>` and a file-scoped waiver see the
            // finding on the record they examine; a locator no changed record cites
            // is not reported. Without the option, one finding on the first citer.
            let anchors: Vec<std::path::PathBuf> = if scoped {
                self.changed
                    .get(&locator)
                    .map(|c| c.iter().cloned().collect())
                    .unwrap_or_default()
            } else {
                vec![paths.iter().next().expect("checked len >= 2 above").clone()]
            };
            for anchor in anchors {
                findings.push(Finding::new(
                    RULE_EMBODIMENT_LOCATOR_PROMOTION_CANDIDATE,
                    FindingSeverity::Warning,
                    anchor,
                    ActionSource::new("locator-promotion-candidate"),
                    format!(
                        "locator '{locator}' is cited by {} records ({}) -- consider promoting to a shared claim record",
                        paths.len(),
                        names.join(", ")
                    ),
                ));
            }
        }
        findings
    }
}

/// Rule (`MILE-138`): a record whose `Status` is not an accepted status cannot
/// state an `Embodiment` of `Implemented` or `Verified`. Accepted means the
/// type's declared `statuses.success`; a type declaring none falls back to the
/// rule's `accepted_statuses` option, and with neither it is not examined
/// (the narrowest reading: no guess at which status means accepted).
pub fn embodiment_requires_accepted_status(
    records: &[Record],
    config: &Config,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_EMBODIMENT_REQUIRES_ACCEPTED_STATUS;
    use crate::config::RelationRole::{EmbodimentState, Status};
    let mut findings = Vec::new();
    let declared = statuses_by_type(config);
    let fallback: Vec<String> = config
        .rules
        .get(RULE_ID)
        .and_then(|s| s.accepted_statuses.clone())
        .unwrap_or_default();
    // A type's own success terminals win; the option only stands in for a type
    // declaring none.
    let accepted_for = |record_type: &str| -> Vec<String> {
        match declared.get(record_type) {
            Some(d) if !d.success.is_empty() => {
                let mut v = d.success.clone();
                v.extend(d.claim_retained.iter().cloned());
                v
            }
            _ => fallback.clone(),
        }
    };
    let candidates = declared_slots_for_roles(records, config, &[Status, EmbodimentState]);

    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Record,
        candidates,
        |record| *record,
        |record| {
            let status_field = relation_field_name(config, &record.record_type, Status);
            let state_field = relation_field_name(config, &record.record_type, EmbodimentState);
            let status = match declared_value(record, status_field) {
                Ok(v) if !v.trim().is_empty() => v.trim(),
                Ok(_) => return Outcome::Absent,
                Err(outcome) => return outcome,
            };
            let stated = match declared_value(record, state_field) {
                Ok(v) if !v.trim().is_empty() => v.trim(),
                Ok(_) => return Outcome::Absent,
                Err(outcome) => return outcome,
            };
            let accepted = accepted_for(&record.record_type);
            if accepted.is_empty() {
                // No declared accepted status: eligible, but nothing to judge by.
                return Outcome::Absent;
            }
            if config.embodiment.claims_built(stated)
                && !accepted.iter().any(|a| a.trim() == status)
            {
                findings.push(Finding::new(
                    RULE_ID,
                    FindingSeverity::Error,
                    record.path.clone(),
                    ActionSource::new("embodiment-state-not-accepted").field(state_field),
                    format!(
                        "{state_field} '{stated}' cannot be stated while {status_field} is '{status}' (accepted: {})",
                        accepted.join(", ")
                    ),
                ));
            }
            Outcome::Examined
        },
    );

    (
        RuleExecution::ran(RULE_ID, population, examined_records),
        findings,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::*;

    #[test]
    fn other_readers_see_the_bare_path_whatever_the_pin_or_scope() {
        let h = "a".repeat(64);
        let value = format!("code:./src/a.rs#Foo@sha256:{h}, test:t.rs, spec:s.md@sha256:ABC");
        assert_eq!(parse_realized_by(&value).code, vec!["src/a.rs".to_string()]);
        assert!(
            realized_by_locator_paths(&value, &EmbodimentDecl::default())
                .contains(&"src/a.rs".to_string())
        );
        // A malformed pin is neither a pin nor a path; the existence rule
        // reports it, and every other reader still has a path to name.
        assert_eq!(
            parse_realized_by(&value).spec,
            vec!["s.md@sha256:ABC".to_string()]
        );
    }

    // ---- scoped locators (ADR-74) ------------------------------------------------

    fn scoped_config() -> Config {
        let mut config = embodiment_config();
        config.locator_resolvers = vec![yaml_serde::from_str(
            r#"
name: rust
glob: "**/*.rs"
start: '^\s*(pub\s+)?(fn|struct)\s+{symbol}\b'
end: brace_balanced
"#,
        )
        .unwrap()];
        config
    }

    /// The findings of one `Realized-by` value over files `a.rs` (valid) and
    /// `bin.rs` (not UTF-8).
    fn exists_messages(value: &str) -> Vec<String> {
        use crate::locator::FileText;
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            &format!("---\nRealized-by: '{value}'\n---\n"),
        );
        let present = |p: &str| matches!(p, "a.rs" | "bin.rs" | "weird#1.md" | "docs/c.md");
        let read = |p: &str| {
            std::rc::Rc::new(match p {
                "a.rs" => FileText::Text("fn one() {\n}\nfn two() {\n}\nfn two() {\n}\n".into()),
                "bin.rs" => FileText::NotUtf8,
                "docs/c.md" => FileText::Text("Foo\n".into()),
                _ => FileText::Missing,
            })
        };
        let (_, findings) =
            embodiment_locator_exists(&[r], &scoped_config(), &[], &present, &read, &|_| false);
        findings.into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn a_pinned_scope_that_resolves_is_silent() {
        let h = "a".repeat(64);
        assert!(exists_messages(&format!(
            "code:a.rs#one@sha256:{h}, code:a.rs#L1-L2@sha256:{h}"
        ))
        .is_empty());
    }

    #[test]
    fn a_scope_without_a_pin_is_reported_and_names_the_authoring_route() {
        let m = exists_messages("code:a.rs#one");
        assert_eq!(m.len(), 1, "{m:?}");
        assert!(
            m[0].contains("without a pin") && m[0].contains("urzua fix --pin --apply"),
            "{m:?}"
        );
    }

    #[test]
    fn every_scope_failure_is_one_finding_with_its_reason() {
        let h = "b".repeat(64);
        let cases = [
            (format!("code:a.rs#missing@sha256:{h}"), "matches nothing"),
            (format!("code:a.rs#two@sha256:{h}"), "ambiguous"),
            (format!("code:a.rs#L1-L99@sha256:{h}"), "beyond the end"),
            (format!("code:bin.rs#L1@sha256:{h}"), "not valid UTF-8"),
            (
                format!("code:docs/c.md#Foo@sha256:{h}"),
                "no locator resolver",
            ),
            (
                "code:a.rs#one@abcdef1".to_string(),
                "commit anchor not yet supported",
            ),
            (format!("code:a.rs#one::<T>::f@sha256:{h}"), "unsupported"),
        ];
        for (value, reason) in cases {
            let m = exists_messages(&value);
            assert_eq!(m.len(), 1, "{value}: {m:?}");
            assert!(m[0].contains(reason), "{value}: {m:?}");
        }
    }

    #[test]
    fn a_locator_that_does_not_parse_is_a_malformed_finding_not_a_missing_path() {
        let h = "c".repeat(64);
        for value in [
            "code:a.rs#L0".to_string(),
            "code:a.rs#L40-L10".to_string(),
            format!("code:a.rs@abcdef1@sha256:{h}"),
            "spec:s.md@sha256:ABC".to_string(),
            "code:src/**#Foo".to_string(),
        ] {
            let m = exists_messages(&value);
            assert_eq!(m.len(), 1, "{value}: {m:?}");
            assert!(
                m[0].contains("does not parse") && m[0].contains("grammar"),
                "{value}: {m:?}"
            );
            assert!(!m[0].contains("not in the working tree"), "{value}: {m:?}");
        }
        // A `#` that is not a scope, on a file that is not there: a malformed
        // scope naming the grammar, not a plain missing path.
        let m = exists_messages("code:gone#1.md");
        assert!(
            m[0].contains("grammar") && !m[0].contains("not in the working tree"),
            "{m:?}"
        );
        // The same text naming a file that is there passes.
        assert!(exists_messages("code:weird#1.md").is_empty());
    }

    #[test]
    fn a_comma_inside_a_locator_path_is_part_of_the_path_observed_failing() {
        let r = parse_realized_by("code:src/weird,name.rs, test:tests/a, b.rs");
        assert_eq!(r.code, vec!["src/weird,name.rs".to_string()]);
        assert_eq!(r.test, vec!["tests/a, b.rs".to_string()]);
        let entries = crate::locator::realized_by_locators("spec:docs/x,y.md,code:src/a.rs");
        let paths: Vec<_> = entries
            .iter()
            .map(|e| e.parsed.as_ref().unwrap().path.clone())
            .collect();
        assert_eq!(paths, vec!["docs/x,y.md", "src/a.rs"]);
    }

    #[test]
    fn a_comma_followed_by_a_category_prefix_separates_entries() {
        let r = parse_realized_by("code:a.rs,test:b.rs ,  spec:c.md");
        assert_eq!(r.code, vec!["a.rs".to_string()]);
        assert_eq!(r.test, vec!["b.rs".to_string()]);
        assert_eq!(r.spec, vec!["c.md".to_string()]);
    }

    #[test]
    fn a_comma_followed_by_an_unknown_prefix_starts_its_own_entry() {
        // `docs` names no category, but it is an entry of its own, so
        // `embodiment.locator-exists` can name it (`MILE-405`).
        let r = parse_realized_by("code:a.rs, docs:b.md, weird,name.rs");
        assert_eq!(r.code, vec!["a.rs".to_string()]);
        assert_eq!(r.other["docs"], vec!["b.md, weird,name.rs".to_string()]);
    }

    #[test]
    fn a_claim_older_than_claim_max_age_days_warns_and_only_when_declared() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nEmbodiment: Implemented\nRealized-by: code:src/lib.rs\n---\n",
        );
        let ages: HashMap<PathBuf, u64> = [(r.path.clone(), 40)].into();
        let run = |config: &Config| {
            embodiment_consistency(
                std::slice::from_ref(&r),
                config,
                &HashSet::new(),
                &HashSet::new(),
                &Default::default(),
                &ages,
            )
            .1
        };
        assert!(run(&embodiment_config()).is_empty());
        let with_max = |days: u32| {
            let mut config = embodiment_config();
            let setting: crate::config::RuleSetting =
                yaml_serde::from_str(&format!("{{level: warn, claim_max_age_days: {days}}}"))
                    .unwrap();
            config
                .rules
                .insert(RULE_EMBODIMENT_CONSISTENCY.to_string(), setting);
            config
        };
        let findings = run(&with_max(30));
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("40 days"), "{findings:?}");
        assert!(
            run(&with_max(40)).is_empty(),
            "exactly at the limit is not over it"
        );
    }

    #[test]
    fn a_slot_declared_only_as_required_is_still_a_declared_slot() {
        // `known_fields` is documented as the fields a type carries *beyond*
        // `required_fields`, so a type that requires `Realized-by` declares it
        // just as much as one that lists it as known. Selecting candidates from
        // `known_fields` alone handed these rules nothing, and a rule handed
        // nothing reports a clean `eligible: 0` -- the ADR-55 shape.
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nEmbodiment: Verified\nRealized-by: code:src/lib.rs\n---\n",
        );
        let config = config_with_types(vec![(
            "adr",
            type_config_pointer(&["Embodiment", "Realized-by"], None, None, None),
        )]);

        let (exec, findings) = embodiment_consistency(
            &[r],
            &config,
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
            &HashMap::new(),
        );
        let population = exec
            .population
            .expect("the rule must state what it was handed");
        assert_eq!(
            (population.eligible(), population.examined()),
            (1, 1),
            "the pair is declared, so the record is a candidate the rule judged"
        );
        assert_eq!(findings.len(), 1, "Verified disagrees with Implemented");
    }

    /// `MILE-150`: an `exclude_files` entry that names no tracked file directly
    /// in the type's `dir` is a stale exclusion, reported rather than ignored.
    #[test]
    fn an_exclude_files_entry_matching_no_file_is_a_warning_observed_failing() {
        let yaml = "schema_version: 2\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    exclude_files: [\"README.md\", \"gone.md\"]\n";
        let config = crate::config::parse(yaml).unwrap();
        let path = PathBuf::from(".urzua/config.yaml");
        let tracked = vec![
            PathBuf::from("docs/adr/README.md"),
            PathBuf::from("docs/adr/ADR-1-a.md"),
            // Same name one level down is not directly in `dir`.
            PathBuf::from("docs/adr/sub/gone.md"),
        ];
        let (_, findings) =
            type_dir_matches_nothing(&config, &path, &HashMap::new(), &|_| true, &tracked);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].severity, FindingSeverity::Warning);
        assert_eq!(findings[0].file, path);
        assert!(findings[0].message.contains("gone.md"), "{findings:?}");
        assert!(findings[0].message.contains("'adr'"), "{findings:?}");
    }

    /// BUG-49, found live: `ADR-42` named `.urzua/config.toml` for two days
    /// after `ADR-52` deleted it, and nothing reported it.
    /// A declared type with no records may be exactly right, so the finding is
    /// an *absent* directory rather than an empty one.
    #[test]
    fn an_empty_declared_directory_is_not_a_finding() {
        let yaml = "schema_version: 2\nrecord_types:\n  present:\n    dir: \"docs/present\"\n  absent:\n    dir: \"docs/absent\"\n";
        let config = crate::config::parse(yaml).unwrap();
        let path = PathBuf::from(".urzua/config.yaml");

        // docs/present exists and is empty; docs/absent does not exist.
        let exists = |d: &str| d == "docs/present";
        let (exec, findings) =
            type_dir_matches_nothing(&config, &path, &HashMap::new(), &exists, &[]);

        assert_eq!(examined(&exec), 2, "both types are examined");
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("docs/absent"), "{findings:?}");
        assert!(!findings[0].message.contains("present"), "{findings:?}");
    }

    #[test]
    fn a_locator_naming_an_untracked_file_on_disk_is_its_own_variant_observed_failing() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nRealized-by: code:src/real.rs, code:src/drafted.rs, code:src/gone.rs\n---\n",
        );
        let present = |p: &str| p == "src/real.rs";
        let untracked_on_disk = |p: &str| p == "src/drafted.rs";
        let (_, findings) = embodiment_locator_exists(
            std::slice::from_ref(&r),
            &embodiment_config(),
            &[],
            &present,
            &crate::locator::no_file_text,
            &untracked_on_disk,
        );
        assert_eq!(findings.len(), 2, "{findings:?}");
        let drafted = findings
            .iter()
            .find(|f| f.message.contains("drafted"))
            .unwrap();
        assert_eq!(drafted.action_source.variant, "locator-untracked");
        assert!(
            drafted
                .message
                .contains("exists on disk but is not tracked by git"),
            "{}",
            drafted.message
        );
        let gone = findings
            .iter()
            .find(|f| f.message.contains("gone"))
            .unwrap();
        assert_eq!(gone.action_source.variant, "locator-missing");
        assert!(gone.message.contains("not in the working tree"));
    }

    fn with_result_tier(mut config: Config) -> Config {
        config.embodiment.tiers.insert(
            0,
            crate::embodiment_model::TierDecl {
                state: "Evaluated".to_string(),
                evidence: Evidence::from_name("result"),
                claims_built: true,
            },
        );
        config
    }

    fn locator_findings(config: &Config, value: &str) -> Vec<Finding> {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            &format!("---\nRealized-by: {value}\n---\n"),
        );
        embodiment_locator_exists(
            std::slice::from_ref(&r),
            config,
            &[],
            &|p: &str| p == "src/real.rs" || p == "out/run.json",
            &crate::locator::no_file_text,
            &|_| false,
        )
        .1
    }

    #[test]
    fn a_locator_whose_prefix_no_category_names_is_reported_observed_failing() {
        let findings = locator_findings(
            &embodiment_config(),
            "code:src/real.rs, tests:src/real.rs, result:out/run.json",
        );
        let variants: Vec<&str> = findings.iter().map(|f| f.action_source.variant).collect();
        assert_eq!(
            variants,
            ["locator-category-unknown", "locator-category-unknown"],
            "{findings:?}"
        );
        assert!(
            findings[0].message.contains("'tests'"),
            "{}",
            findings[0].message
        );
        assert!(findings[1].message.contains("'result'"));
        assert_eq!(findings[0].file, PathBuf::from("docs/adr/ADR-1-x.md"));
    }

    #[test]
    fn a_category_a_tier_declares_is_evidence_at_that_tier() {
        let config = with_result_tier(embodiment_config());
        config.embodiment.validate().unwrap();
        assert!(locator_findings(&config, "code:src/real.rs, result:out/run.json").is_empty());
        let parsed = parse_realized_by("code:src/real.rs, result:out/run.json");
        assert_eq!(
            compute_embodiment(&config.embodiment, &parsed, false, false, false),
            "Evaluated"
        );
        let code_only = parse_realized_by("code:src/real.rs");
        assert_eq!(
            compute_embodiment(&config.embodiment, &code_only, false, false, false),
            "Implemented"
        );
        assert_eq!(
            compute_embodiment(
                &embodiment_config().embodiment,
                &parsed,
                false,
                false,
                false
            ),
            "Implemented",
            "an undeclared category lifts no tier"
        );
    }

    #[test]
    fn realized_by_text_outside_a_recognised_entry_is_reported_observed_failing() {
        for value in ["src/a.rs", "Code:src/a.rs", "src/a.rs, code:src/real.rs"] {
            let r = record(
                "docs/adr/ADR-1-x.md",
                "adr",
                &format!("---\nRealized-by: {value}\n---\n"),
            );
            let (_, findings) = embodiment_locator_exists(
                std::slice::from_ref(&r),
                &embodiment_config(),
                &[],
                &|p: &str| p == "src/real.rs",
                &crate::locator::no_file_text,
                &|_| false,
            );
            assert_eq!(findings.len(), 1, "{value}: {findings:?}");
            assert_eq!(findings[0].action_source.variant, "locator-malformed");
            assert!(
                findings[0].message.contains("not a recognised entry"),
                "{value}"
            );
        }
    }

    #[test]
    fn a_locator_naming_a_missing_path_is_an_error_observed_failing() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nRealized-by: code:src/real.rs, code:src/gone.rs\n---\n",
        );
        let present = |p: &str| p == "src/real.rs";

        let (exec, findings) = embodiment_locator_exists(
            std::slice::from_ref(&r),
            &embodiment_config(),
            &[],
            &present,
            &crate::locator::no_file_text,
            &|_| false,
        );
        // One candidate per declared slot, whatever its locator count: the
        // population is the rule's input, not its work count.
        assert_eq!(examined(&exec), 1);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, FindingSeverity::Error);
        assert!(findings[0].message.contains("src/gone.rs"), "{findings:?}");

        // Every locator present means silence, not a rule that cannot fire.
        let all_there = |_: &str| true;
        let (_, none) = embodiment_locator_exists(
            std::slice::from_ref(&r),
            &embodiment_config(),
            &[],
            &all_there,
            &crate::locator::no_file_text,
            &|_| false,
        );
        assert!(none.is_empty(), "{none:?}");

        // An empty locator names nothing, and the repo root exists -- so it
        // passed a raw existence check while still computing to `Implemented`.
        let empty = record(
            "docs/adr/ADR-2-y.md",
            "adr",
            "---\nRealized-by: 'code:'\n---\n",
        );
        let (_, findings) = embodiment_locator_exists(
            &[empty],
            &embodiment_config(),
            &[],
            &all_there,
            &crate::locator::no_file_text,
            &|_| false,
        );
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(
            findings[0].message.contains("empty locator"),
            "{findings:?}"
        );
    }

    /// Round 30 F3: `./src/b.rs` and `src/../src/b.rs` are the tracked file
    /// `src/b.rs`; the rule reported them "not in the working tree".
    #[test]
    fn a_dot_or_dotdot_spelled_locator_resolves_to_the_tracked_file_observed_failing() {
        let present = |p: &str| p == "src/b.rs";
        for spelled in ["./src/b.rs", "src/../src/b.rs", "src//b.rs", "src/./b.rs"] {
            let r = record(
                "docs/adr/ADR-1-x.md",
                "adr",
                &format!("---\nRealized-by: code:{spelled}\n---\n"),
            );
            let (_, findings) = embodiment_locator_exists(
                std::slice::from_ref(&r),
                &embodiment_config(),
                &[],
                &present,
                &crate::locator::no_file_text,
                &|_| false,
            );
            assert!(findings.is_empty(), "{spelled}: {findings:?}");
        }
        assert_eq!(normalize_locator("../x"), "../x");
        assert_eq!(normalize_locator("/src/b.rs"), "/src/b.rs");
        assert_eq!(normalize_locator("."), ".");
        assert_eq!(normalize_locator(" "), "");
    }

    #[test]
    fn a_type_declaring_a_custom_locator_field_name_is_read_by_that_name_observed_failing() {
        let config = config_with_types(vec![(
            "adr",
            crate::config::RecordTypeConfig {
                exclude_files: Vec::new(),
                relation_fields: Some(crate::config::RelationFields {
                    embodiment_locator: Some("Evidence".to_string()),
                    ..Default::default()
                }),
                ..type_config_pointer(&[], Some(&["Evidence"]), None, None)
            },
        )]);
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nEvidence: code:src/gone.rs\n---\n",
        );
        let present = |_: &str| false;

        let (exec, findings) = embodiment_locator_exists(
            std::slice::from_ref(&r),
            &config,
            &[],
            &present,
            &crate::locator::no_file_text,
            &|_| false,
        );
        assert_eq!(examined(&exec), 1);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("src/gone.rs"), "{findings:?}");
    }

    #[test]
    fn embodiment_disagreeing_with_realized_by_is_a_planted_violation_observed_failing() {
        let r = record(
            "docs/adr/0001-x.md",
            "adr",
            "---\nEmbodiment: Verified\nRealized-by: code:src/lib.rs\n---\n",
        );
        let (exec, findings) = embodiment_consistency(
            &[r],
            &embodiment_config(),
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
            &HashMap::new(),
        );
        assert_eq!(examined(&exec), 1);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("Verified"));
        assert!(findings[0].message.contains("Implemented"));
    }

    #[test]
    fn embodiment_agreeing_with_realized_by_produces_no_finding() {
        let r = record(
            "docs/adr/0001-x.md",
            "adr",
            "---\nEmbodiment: Implemented\nRealized-by: code:src/lib.rs\n---\n",
        );
        let (_, findings) = embodiment_consistency(
            &[r],
            &embodiment_config(),
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
            &HashMap::new(),
        );
        assert!(findings.is_empty(), "unexpected findings: {findings:?}");
    }

    #[test]
    fn a_type_declaring_custom_embodiment_field_names_is_read_by_those_names_observed_failing() {
        let config = config_with_types(vec![(
            "adr",
            crate::config::RecordTypeConfig {
                exclude_files: Vec::new(),
                relation_fields: Some(crate::config::RelationFields {
                    embodiment_state: Some("Phase".to_string()),
                    embodiment_locator: Some("Evidence".to_string()),
                    ..Default::default()
                }),
                ..type_config_pointer(&[], Some(&["Phase", "Evidence"]), None, None)
            },
        )]);
        let r = record(
            "docs/adr/0001-x.md",
            "adr",
            "---\nPhase: Verified\nEvidence: code:src/lib.rs\n---\n",
        );
        let (exec, findings) = embodiment_consistency(
            &[r],
            &config,
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
            &HashMap::new(),
        );
        assert_eq!(examined(&exec), 1);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("Phase"));
        assert!(findings[0].message.contains("Evidence"));
    }

    #[test]
    fn a_test_locator_outranks_a_code_locator() {
        let realized = parse_realized_by("code:src/lib.rs, test:tests/it.rs");
        assert_eq!(
            compute_embodiment(&EmbodimentDecl::default(), &realized, false, false, false),
            "Verified"
        );
    }

    #[test]
    fn a_drifted_record_computes_to_drift_detected_regardless_of_tier() {
        let realized = parse_realized_by("code:src/lib.rs, test:tests/it.rs");
        assert_eq!(
            compute_embodiment(&EmbodimentDecl::default(), &realized, true, false, false),
            "Drift detected"
        );
    }

    #[test]
    fn a_record_marked_drifted_produces_a_finding_even_when_verified_matches_its_tier() {
        let r = record(
            "docs/adr/0001-x.md",
            "adr",
            "---\nEmbodiment: Verified\nRealized-by: code:src/lib.rs, test:tests/it.rs\n---\n",
        );
        let mut drifted = HashSet::new();
        drifted.insert(r.path.clone());
        let (_, findings) = embodiment_consistency(
            &[r],
            &embodiment_config(),
            &drifted,
            &HashSet::new(),
            &Default::default(),
            &HashMap::new(),
        );
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("Drift detected"));
    }

    #[test]
    fn a_record_missing_half_the_pair_is_handed_to_the_rule_and_not_judged() {
        let r = record(
            "docs/adr/0001-x.md",
            "adr",
            "---\nEmbodiment: Not started\n---\n",
        );
        let (exec, findings) = embodiment_consistency(
            &[r],
            &embodiment_config(),
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
            &HashMap::new(),
        );
        let population = exec
            .population
            .expect("the rule must state what it was handed");
        assert_eq!(
            (population.eligible(), population.examined()),
            (1, 0),
            "the type declares both fields, so the record is a candidate that reached no verdict"
        );
        assert!(findings.is_empty());
    }

    #[test]
    fn realized_by_locator_paths_flattens_all_three_categories() {
        let paths = realized_by_locator_paths(
            "spec:docs/rfc/0001-x.md, code:src/lib.rs, test:tests/it.rs",
            &EmbodimentDecl::default(),
        );
        assert_eq!(
            paths,
            vec!["docs/rfc/0001-x.md", "src/lib.rs", "tests/it.rs"]
        );
    }

    #[test]
    fn a_locator_cited_by_two_records_is_a_promotion_candidate_observed_failing() {
        let a = record(
            "docs/adr/0001-x.md",
            "adr",
            "---\nRealized-by: code:src/shared.rs\n---\n",
        );
        let b = record(
            "docs/adr/0002-y.md",
            "adr",
            "---\nRealized-by: code:src/shared.rs\n---\n",
        );
        let (exec, findings) =
            embodiment_locator_promotion_candidate(&[a, b], &embodiment_config(), None);
        assert_eq!(examined(&exec), 2);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("src/shared.rs"));
    }

    #[test]
    fn one_record_citing_the_same_locator_under_two_categories_is_not_a_promotion_candidate() {
        // A single record's own code: and test: locators both naming the
        // same file is one record, not two independent citers -- promotion
        // exists for cross-record duplication, never cross-category
        // duplication within a single record's own Realized-by.
        let a = record(
            "docs/adr/0001-x.md",
            "adr",
            "---\nRealized-by: code:src/shared.rs, test:src/shared.rs\n---\n",
        );
        let (_, findings) =
            embodiment_locator_promotion_candidate(&[a], &embodiment_config(), None);
        assert!(findings.is_empty(), "unexpected findings: {findings:?}");
    }

    #[test]
    fn a_locator_cited_by_only_one_record_is_not_a_promotion_candidate() {
        let a = record(
            "docs/adr/0001-x.md",
            "adr",
            "---\nRealized-by: code:src/a.rs\n---\n",
        );
        let (_, findings) =
            embodiment_locator_promotion_candidate(&[a], &embodiment_config(), None);
        assert!(findings.is_empty());
    }

    fn back_pointer_record(embodiment: &str, realized_by: &str) -> Record {
        record(
            "docs/adr/0001-x.md",
            "adr",
            &format!("---\nEmbodiment: '{embodiment}'\nRealized-by: '{realized_by}'\n---\n"),
        )
    }

    fn sticky_config(states: &str) -> Config {
        let mut config = embodiment_config();
        let setting: crate::config::RuleSetting = yaml_serde::from_str(&format!(
            "{{level: warn, claim_max_age_days: 10, sticky_states: {states}}}"
        ))
        .unwrap();
        config
            .rules
            .insert(RULE_EMBODIMENT_CONSISTENCY.to_string(), setting);
        config
    }

    fn sticky_findings(config: &Config, records: &[Record], age: u64) -> (usize, Vec<Finding>) {
        let ages: HashMap<PathBuf, u64> = records.iter().map(|r| (r.path.clone(), age)).collect();
        let (exec, findings) = embodiment_consistency(
            records,
            config,
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
            &ages,
        );
        (exec.population.unwrap().examined(), findings)
    }

    #[test]
    fn a_declared_sticky_state_is_not_drift_and_a_neighbour_still_is_observed_failing() {
        let mut deprecated = back_pointer_record("Deprecated", "code:src/x.rs");
        deprecated.path = PathBuf::from("docs/adr/0001-a.md");
        let mut inactive = back_pointer_record("Inactive", "spec:docs/x.md");
        inactive.path = PathBuf::from("docs/adr/0002-b.md");
        let mut neighbour = back_pointer_record("Verified", "spec:docs/x.md");
        neighbour.path = PathBuf::from("docs/adr/0003-c.md");
        let records = [deprecated, inactive, neighbour];
        let (examined, findings) =
            sticky_findings(&sticky_config("[Deprecated, Inactive]"), &records, 5);
        assert_eq!(examined, 3, "a sticky record is examined, not skipped");
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].file.ends_with("0003-c.md"), "{findings:?}");
    }

    #[test]
    fn with_no_sticky_states_declared_deprecated_is_drift_as_before() {
        let records = [back_pointer_record("Deprecated", "code:src/x.rs")];
        let (_, findings) = sticky_findings(&embodiment_config(), &records, 5);
        assert_eq!(findings.len(), 1, "{findings:?}");
    }

    #[test]
    fn only_the_declared_states_are_sticky() {
        let records = [back_pointer_record("Inactive", "code:src/x.rs")];
        let (_, findings) = sticky_findings(&sticky_config("[Deprecated]"), &records, 5);
        assert_eq!(findings.len(), 1, "{findings:?}");
    }

    #[test]
    fn a_sticky_state_is_not_a_verification_claim_so_it_draws_no_age_warning() {
        let records = [back_pointer_record("Deprecated", "code:src/x.rs")];
        let (_, findings) = sticky_findings(&sticky_config("[Deprecated]"), &records, 400);
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_sticky_state_with_no_realized_by_is_examined_and_clean() {
        let (examined, findings) = sticky_findings(
            &sticky_config("[Deprecated]"),
            &[no_locators("Deprecated")],
            5,
        );
        assert_eq!((examined, findings.len()), (1, 0));
    }

    fn consistency(r: Record, code: bool, test: bool) -> Vec<Finding> {
        let evidence = BackPointerEvidence {
            code: if code {
                HashSet::from([r.path.clone()])
            } else {
                HashSet::new()
            },
            test: if test {
                HashSet::from([r.path.clone()])
            } else {
                HashSet::new()
            },
            ..Default::default()
        };
        let (_, findings) = embodiment_consistency(
            &[r],
            &embodiment_config(),
            &HashSet::new(),
            &HashSet::new(),
            &evidence,
            &HashMap::new(),
        );
        findings
    }

    fn no_locators(embodiment: &str) -> Record {
        record(
            "docs/adr/0001-x.md",
            "adr",
            &format!("---\nEmbodiment: '{embodiment}'\n---\n"),
        )
    }

    #[test]
    fn a_test_back_pointer_computes_verified_observed_failing() {
        let r = back_pointer_record("Verified", "code:src/x.rs");
        assert!(consistency(r, true, true).is_empty());
        let r = back_pointer_record("Implemented", "code:src/x.rs");
        let findings = consistency(r, true, true);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("'Verified'"));
        assert!(findings[0].message.contains("test back-pointers"));
    }

    #[test]
    fn a_code_only_back_pointer_does_not_reach_verified() {
        let r = back_pointer_record("Verified", "code:src/x.rs");
        assert_eq!(consistency(r, true, false).len(), 1);
    }

    #[test]
    fn a_record_with_no_realized_by_is_judged_when_cited_observed_failing() {
        let findings = consistency(no_locators("Not started"), true, false);
        assert_eq!(findings.len(), 1, "{findings:?}");
        let m = &findings[0].message;
        assert!(m.contains("'Implemented'"), "{m}");
        assert!(m.contains("source back-pointers"), "{m}");
        assert!(m.contains("no Realized-by field"), "{m}");
        assert!(consistency(no_locators("Implemented"), true, false).is_empty());
        assert!(consistency(no_locators("Verified"), false, true).is_empty());
    }

    #[test]
    fn a_tier_claim_with_no_evidence_of_either_kind_is_reported() {
        for tier in ["Verified", "Implemented"] {
            let findings = consistency(no_locators(tier), false, false);
            assert_eq!(findings.len(), 1, "{tier}: {findings:?}");
            let m = &findings[0].message;
            assert!(m.contains(&format!("stated Embodiment '{tier}'")), "{m}");
            assert!(m.contains("'Not started'"), "{m}");
            assert!(m.contains("no Realized-by field"), "{m}");
            assert!(m.contains("no back-pointer cites it"), "{m}");
        }
    }

    #[test]
    fn a_record_stating_no_tier_with_no_evidence_stays_unjudged_and_unexamined() {
        for stated in ["Not started", "Specified", "Deprecated"] {
            let r = no_locators(stated);
            assert!(consistency(r.clone(), false, false).is_empty(), "{stated}");
            let (exec, _) = embodiment_consistency(
                &[r],
                &embodiment_config(),
                &HashSet::new(),
                &HashSet::new(),
                &Default::default(),
                &HashMap::new(),
            );
            assert_eq!(exec.population.unwrap().examined(), 0, "{stated}");
        }
    }

    #[test]
    fn a_tier_claim_with_no_evidence_is_examined_in_the_census() {
        let r = no_locators("Verified");
        let (exec, _) = embodiment_consistency(
            &[r],
            &embodiment_config(),
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
            &HashMap::new(),
        );
        assert_eq!(exec.population.unwrap().examined(), 1);
    }

    #[test]
    fn a_finding_that_used_no_back_pointer_names_only_realized_by() {
        let findings = consistency(
            back_pointer_record("Verified", "spec:docs/x.md"),
            false,
            false,
        );
        assert!(
            findings[0].message.ends_with("computed from Realized-by"),
            "{findings:?}"
        );
    }

    #[test]
    fn a_back_pointer_lifts_a_specified_record_to_implemented_observed_failing() {
        let r = back_pointer_record("Implemented", "spec:docs/x.md");
        let cited = HashSet::from([r.path.clone()]);
        let (_, findings) = embodiment_consistency(
            &[r],
            &embodiment_config(),
            &HashSet::new(),
            &HashSet::new(),
            &BackPointerEvidence {
                code: cited.clone(),
                ..Default::default()
            },
            &HashMap::new(),
        );
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn without_a_back_pointer_the_same_record_still_computes_specified() {
        let r = back_pointer_record("Implemented", "spec:docs/x.md");
        let (_, findings) = embodiment_consistency(
            &[r],
            &embodiment_config(),
            &HashSet::new(),
            &HashSet::new(),
            &Default::default(),
            &HashMap::new(),
        );
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("Specified"));
    }

    #[test]
    fn a_back_pointer_never_outranks_a_test_locator_or_a_drift() {
        let none = RealizedBy::default();
        assert_eq!(
            compute_embodiment(&EmbodimentDecl::default(), &none, false, true, false),
            "Implemented"
        );
        let verified = RealizedBy {
            test: vec!["t.rs".into()],
            ..Default::default()
        };
        assert_eq!(
            compute_embodiment(&EmbodimentDecl::default(), &verified, false, true, false),
            "Verified"
        );
        assert_eq!(
            compute_embodiment(&EmbodimentDecl::default(), &none, true, true, false),
            "Drift detected"
        );
    }

    #[test]
    fn fresh_drift_accepts_either_the_tier_or_drift_detected_observed_failing() {
        let fresh: HashSet<PathBuf> = [PathBuf::from("docs/adr/ADR-1-x.md")].into();
        let run = |stated: &str, fresh: &HashSet<PathBuf>| {
            let r = record(
                "docs/adr/ADR-1-x.md",
                "adr",
                &format!("---\nEmbodiment: '{stated}'\nRealized-by: code:src/lib.rs\n---\n"),
            );
            embodiment_consistency(
                &[r],
                &embodiment_config(),
                &HashSet::new(),
                fresh,
                &Default::default(),
                &HashMap::new(),
            )
            .1
        };
        assert!(run("Drift detected", &fresh).is_empty());
        assert!(run("Implemented", &fresh).is_empty());
        assert_eq!(run("Verified", &fresh).len(), 1);
        // Without the fresh marker a stated `Drift detected` still disagrees.
        assert_eq!(run("Drift detected", &HashSet::new()).len(), 1);
    }

    // ---- embodiment.requires-accepted-status (MILE-138)

    fn accepted_config(statuses: Option<&str>, option: Option<&str>) -> Config {
        let mut t = type_config_pointer(&[], Some(&["Status", "Embodiment"]), None, None);
        t.statuses = statuses.map(|y| yaml_serde::from_str(y).unwrap());
        let mut config = config_with_types(vec![("adr", t)]);
        let opt = option
            .map(|o| format!(", accepted_statuses: {o}"))
            .unwrap_or_default();
        let setting: crate::config::RuleSetting =
            yaml_serde::from_str(&format!("{{level: warn{opt}}}")).unwrap();
        config.rules.insert(
            RULE_EMBODIMENT_REQUIRES_ACCEPTED_STATUS.to_string(),
            setting,
        );
        config
    }

    const DECLARED: &str =
        "{values: [Proposed, Accepted, Rejected], success: [Accepted], failure: [Rejected]}";

    fn adr(status: &str, embodiment: &str) -> Record {
        record(
            "docs/adr/ADR-1-x.md",
            "adr",
            &format!("---\nStatus: '{status}'\nEmbodiment: '{embodiment}'\n---\n"),
        )
    }

    #[test]
    fn a_proposed_record_stating_implemented_or_verified_is_a_finding_observed_failing() {
        for stated in ["Implemented", "Verified"] {
            let (exec, findings) = embodiment_requires_accepted_status(
                &[adr("Proposed", stated)],
                &accepted_config(Some(DECLARED), None),
            );
            assert_eq!(examined(&exec), 1);
            assert_eq!(findings.len(), 1, "{stated}: {findings:?}");
            assert!(findings[0].message.contains("Proposed"));
            assert!(findings[0].message.contains(stated));
        }
    }

    #[test]
    fn a_claim_retained_status_keeps_its_claim_observed_failing() {
        let retained = "{values: [Proposed, Accepted, Superseded], success: [Accepted], claim_retained: [Superseded]}";
        let (exec, findings) = embodiment_requires_accepted_status(
            &[
                adr("Superseded", "Implemented"),
                adr("Proposed", "Implemented"),
            ],
            &accepted_config(Some(retained), None),
        );
        assert_eq!(examined(&exec), 2);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("Proposed"));
        // Without the list the Superseded record is a finding.
        let (_, findings) = embodiment_requires_accepted_status(
            &[adr("Superseded", "Implemented")],
            &accepted_config(
                Some("{values: [Proposed, Accepted, Superseded], success: [Accepted]}"),
                None,
            ),
        );
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn the_same_record_accepted_is_not_a_finding() {
        let (exec, findings) = embodiment_requires_accepted_status(
            &[adr("Accepted", "Verified")],
            &accepted_config(Some(DECLARED), None),
        );
        assert_eq!(examined(&exec), 1);
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn specified_and_inactive_on_a_proposed_record_are_not_flagged() {
        for stated in ["Specified", "Inactive", "Not started"] {
            let (exec, findings) = embodiment_requires_accepted_status(
                &[adr("Proposed", stated)],
                &accepted_config(Some(DECLARED), None),
            );
            assert_eq!(examined(&exec), 1);
            assert!(findings.is_empty(), "{stated}: {findings:?}");
        }
    }

    #[test]
    fn a_type_declaring_no_success_uses_the_option_and_without_it_is_not_examined() {
        let r = adr("Proposed", "Implemented");
        let with = accepted_config(None, Some("[Accepted]"));
        let (exec, findings) = embodiment_requires_accepted_status(&[r.clone()], &with);
        assert_eq!((examined(&exec), findings.len()), (1, 1));
        let ok = adr("Accepted", "Implemented");
        assert!(embodiment_requires_accepted_status(&[ok], &with)
            .1
            .is_empty());

        let (exec, findings) =
            embodiment_requires_accepted_status(&[r], &accepted_config(None, None));
        assert_eq!(examined(&exec), 0, "no accepted status is known");
        assert_eq!(exec.population.as_ref().unwrap().eligible(), 1);
        assert!(findings.is_empty());
    }

    #[test]
    fn a_declared_success_overrides_the_option() {
        let r = adr("Accepted", "Verified");
        let (_, findings) = embodiment_requires_accepted_status(
            &[r],
            &accepted_config(Some(DECLARED), Some("[Done]")),
        );
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_malformed_last_audit_date_is_reported_and_a_good_or_absent_one_is_not() {
        let mut config = embodiment_config();
        let setting: crate::config::RuleSetting =
            yaml_serde::from_str("{level: warn, drift_grace_days: 7, drift_audit_field: Audited}")
                .unwrap();
        config
            .rules
            .insert(RULE_EMBODIMENT_CONSISTENCY.to_string(), setting);
        let with = |audited: &str| {
            record(
                "docs/adr/0001-x.md",
                "adr",
                &format!(
                    "---\nEmbodiment: 'Specified'\nRealized-by: 'spec:docs/x.md'\n{audited}---\n"
                ),
            )
        };
        let run = |r: Record| {
            embodiment_consistency(
                &[r],
                &config,
                &HashSet::new(),
                &HashSet::new(),
                &Default::default(),
                &HashMap::new(),
            )
            .1
        };
        let bad = run(with("Audited: '2026-13-40'\n"));
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].message.contains("Audited") && bad[0].message.contains("2026-13-40"));
        assert!(run(with("Audited: '2026-11-04'\n")).is_empty());
        assert!(run(with("")).is_empty());
    }
}
