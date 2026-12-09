use super::*;

/// A rule that was handed nothing it could judge: reported
/// `not-applicable`, with no finding.
pub(super) fn not_applicable(rule: &str) -> (RuleExecution, Vec<Finding>) {
    (RuleExecution::not_applicable(rule), Vec::new())
}

/// `census_records` for every rule that reads a record's header: the one place
/// a `header_shape: none` type (`ADR-50`) is classified `OutOfScope`
/// (`MILE-119`). Such a type has nowhere for a header to be, so its
/// `is_unreadable()` is true by construction -- not a parse failure -- and no
/// edit to the record could make the rule apply; the contradiction of declaring
/// fields on it is `config.header-none-has-no-required-fields`'s to name.
/// Gating here rather than in each rule is the point: `BUG-98`, `BUG-124`,
/// `BUG-137`, `BUG-142` and `BUG-147` were each one rule that forgot.
///
/// A rule that never reads a header (`identity.collision`,
/// `filename.title-consistency`, `revision-log.change-class-required`) uses
/// `census_records` directly. The all-rules test in `check_integration.rs`
/// iterates `RULE_TABLE`; each such exemption is the rule's own `header_none`.
pub(super) fn scoped_census_records<'a, T>(
    config: &Config,
    unit: PopulationUnit,
    candidates: Vec<T>,
    record_of: impl Fn(&T) -> &'a Record,
    mut body: impl FnMut(&T) -> Outcome,
) -> (Population, Vec<PathBuf>) {
    census_records(
        unit,
        candidates,
        |candidate| record_of(candidate).path.clone(),
        |candidate| {
            let record = record_of(candidate);
            if let Some(t) = config
                .record_types
                .get(&record.record_type)
                .filter(|t| t.has_no_header())
            {
                return t.header_out_of_scope();
            }
            body(candidate)
        },
    )
}

/// A rule's `scope: changed` applied to one run (`ADR-90`): the records the
/// rule judges are the ones the diff adds or changes, and none when there is no
/// diff. Built by [`changed_only`] only for a rule that declares the option, so
/// a rule that does not has no value of this type and cannot defer anything.
/// The set is the diff's *changed* paths, never its dependents: a nudge is not
/// a defect a change caused in a record it did not touch.
pub struct ChangedOnly {
    changed: Option<HashSet<PathBuf>>,
}

impl ChangedOnly {
    /// Whether `record` is left unjudged: it is not in the changed set, or
    /// there is no diff at all.
    pub fn defers(&self, record: &Record) -> bool {
        self.changed
            .as_ref()
            .is_none_or(|changed| !changed.contains(&record.path))
    }
}

/// `scope: changed` for `rule`, when the repository declared it. `changed_paths`
/// is the run's changed set (`None` without `--base`; the one proposed record
/// for `--stdin-path`).
pub fn changed_only(
    config: &Config,
    rule: &str,
    changed_paths: Option<&[PathBuf]>,
) -> Option<ChangedOnly> {
    config
        .rules
        .get(rule)
        .filter(|s| s.level != crate::config::RuleLevel::Off)
        .and_then(|s| s.scope)
        .map(|crate::config::RuleScope::Changed| ChangedOnly {
            changed: changed_paths.map(|p| p.iter().cloned().collect()),
        })
}

/// One `(record, field)` candidate per field a record's type declares in
/// `fields_by_type` (`BUG-105`): the same construction four rules duplicated,
/// against `HashMap`s of either `Vec<String>` or `HashSet<String>`.
pub(super) fn field_slots<'a, T, C>(
    records: &'a [Record],
    fields_by_type: &'a HashMap<String, C>,
) -> Vec<(&'a Record, &'a T)>
where
    &'a C: IntoIterator<Item = &'a T>,
{
    records
        .iter()
        .filter_map(|record| {
            fields_by_type
                .get(&record.record_type)
                .map(|fields| (record, fields))
        })
        .flat_map(|(record, fields)| fields.into_iter().map(move |field| (record, field)))
        .collect()
}

/// One `(record, field)` candidate per pointer *or* narrative field a
/// record's type declares (`BUG-105`): `pointer_target_status` duplicated
/// `pointer_resolution`'s construction statement-for-statement.
pub(super) fn pointer_and_narrative_slots<'a>(
    records: &'a [Record],
    pointer_fields_by_type: &'a HashMap<String, Vec<String>>,
    narrative_fields_by_type: &'a HashMap<String, Vec<String>>,
) -> Vec<(&'a Record, &'a String)> {
    records
        .iter()
        .flat_map(|record| {
            pointer_fields_by_type
                .get(&record.record_type)
                .into_iter()
                .flatten()
                .chain(
                    narrative_fields_by_type
                        .get(&record.record_type)
                        .into_iter()
                        .flatten(),
                )
                .map(move |field| (record, field))
        })
        .collect()
}

/// One type's projection, by type name, wherever `f` returns `Some` (`ADR-59`):
/// the shape every `*_by_type` projector below shares, so a seventh one is a
/// one-line call instead of another hand-rolled `filter_map`.
pub(super) fn project_by_type<T>(
    config: &Config,
    f: impl Fn(&crate::config::RecordTypeConfig) -> Option<T>,
) -> HashMap<String, T> {
    config
        .record_types
        .iter()
        .filter_map(|(name, cfg)| f(cfg).map(|v| (name.clone(), v)))
        .collect()
}

/// A type's `required_fields`, by type name (`ADR-59`): projected inside the
/// rule that needs it rather than built once and handed in as a bare
/// collection indistinguishable at the call site from a different projection
/// of the same shape.
pub(super) fn required_fields_by_type(config: &Config) -> HashMap<String, Vec<String>> {
    project_by_type(config, |cfg| Some(cfg.required_fields.clone()))
}

/// A type's declared field set, by type name, only for a type that declares
/// `known_fields` (`ADR-59`): `header.field-set-consistency` skips a type
/// declaring only `required_fields` by design, and a map with an entry for
/// every type would silently stop skipping it.
pub(super) fn known_fields_by_type(
    config: &Config,
) -> HashMap<String, std::collections::BTreeSet<crate::values::FieldName>> {
    project_by_type(config, |cfg| {
        cfg.known_fields.as_ref().map(|_| cfg.declared_fields())
    })
}

/// Every field a type declares (`required_fields` ∪ `known_fields`), by type
/// name (`ADR-59`, `BUG-106`).
pub(super) fn declared_fields_by_type(
    config: &Config,
) -> HashMap<String, std::collections::BTreeSet<crate::values::FieldName>> {
    project_by_type(config, |cfg| Some(cfg.declared_fields()))
}

/// A type's `pointer_fields`, by type name, when declared (`ADR-59`).
pub(super) fn pointer_fields_by_type(config: &Config) -> HashMap<String, Vec<String>> {
    project_by_type(config, |cfg| cfg.pointer_fields.clone())
}

/// A type's `narrative_fields`, by type name, when declared (`ADR-59`).
pub(super) fn narrative_fields_by_type(config: &Config) -> HashMap<String, Vec<String>> {
    project_by_type(config, |cfg| cfg.narrative_fields.clone())
}

/// Which of the two kinds a relationship field belongs to (MILE-0090/
/// ADR-0044) -- serialized on every `urzua graph` edge. `Supersedes /
/// Superseded-by` edges also report `Pointer`: its values are always clean
/// comma-separated references or `—`, never prose, so it's pointer-*shaped*
/// even though a different rule (`supersession_reciprocity`, which also
/// checks reciprocity) resolves it -- this enum describes value shape, not
/// which rule produced the edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationKind {
    Pointer,
    Narrative,
}

impl RelationKind {
    fn as_str(self) -> &'static str {
        match self {
            RelationKind::Pointer => "pointer",
            RelationKind::Narrative => "narrative",
        }
    }
}

impl serde::Serialize for RelationKind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// What a category of relationship field means for validation -- data, not
/// per-kind functions (SPEC-0002: "rules are data where possible, not
/// code"). A real third kind, if one is ever decided, is one new `const`
/// here, never a new hardcoded function.
pub(crate) struct FieldKindSpec {
    pub(crate) kind: RelationKind,
    /// Does `header_pointer_field_clean` apply to fields of this kind?
    pub(super) enforce_clean_format: bool,
    /// Does `narrative_field_stale` apply to fields of this kind?
    pub(super) check_target_staleness: bool,
}

pub(crate) const POINTER: FieldKindSpec = FieldKindSpec {
    kind: RelationKind::Pointer,
    enforce_clean_format: true,
    check_target_staleness: false,
};
pub(crate) const NARRATIVE: FieldKindSpec = FieldKindSpec {
    kind: RelationKind::Narrative,
    enforce_clean_format: false,
    check_target_staleness: true,
};

/// Every field, across every configured type, whose `FieldKindSpec`
/// satisfies `capability` -- e.g. `fields_with_capability(config, |k|
/// k.enforce_clean_format)` for `header_pointer_field_clean`. Existence
/// resolution (`pointer_resolution`, `graph`'s dangling check) isn't a
/// capability -- it applies to every declared field regardless of kind, so
/// those two read `pointer_fields`/`narrative_fields` directly instead of
/// going through this helper.
pub(super) fn fields_with_capability(
    config: &Config,
    capability: impl Fn(&FieldKindSpec) -> bool,
) -> HashMap<String, Vec<String>> {
    let mut result = HashMap::new();
    for (type_name, type_config) in &config.record_types {
        let mut fields = Vec::new();
        if capability(&POINTER) {
            if let Some(pointer_fields) = &type_config.pointer_fields {
                fields.extend(pointer_fields.iter().cloned());
            }
        }
        if capability(&NARRATIVE) {
            if let Some(narrative_fields) = &type_config.narrative_fields {
                fields.extend(narrative_fields.iter().cloned());
            }
        }
        if !fields.is_empty() {
            result.insert(type_name.clone(), fields);
        }
    }
    result
}

/// What pairs a deleted record with the one it was renamed or moved to: its
/// `Stable-Id` (trimmed) and its record id (normalised), `None` when either is
/// missing or blank. A rename keeps both; a record that only copies a
/// `Stable-Id` under another id, or has no id, does not pair. The single
/// definition the diff scope and the harness both pair by.
pub fn rename_identity(record: &Record) -> Option<(String, String)> {
    let sid = record.header.get_reserved("Stable-Id")?.trim();
    let id = record_id(record)?;
    (!sid.is_empty()).then(|| {
        (
            sid.to_string(),
            crate::values::RecordId::new(&id).as_str().to_string(),
        )
    })
}

/// A record's own identifier, derived from its filename: `TYPE-NNNN-slug.md`,
/// type prefix explicit in the filename, matching how a record is referenced
/// in prose everywhere else (e.g. `Implements: ADR-36`). Filename-derived,
/// not header-derived, so a record can be referenced before its own header
/// claims anything about itself.
///
/// BUG-2: no fixed digit-count is required (any non-empty numeric prefix
/// resolves) -- a hardcoded 4-digit check here would silently stop matching
/// past 9999 records of one type. Matching itself is done by numeric value
/// (`normalize_id`), not by this string, so `ADR-0034` and a hand-typed
/// `ADR-34` reference resolve identically regardless of padding.
///
/// ADR-36's amendment removed acceptance of the legacy, pre-type-prefix
/// `NNNN-slug.md` shape (BUG-9): it was never a real shape any adopter's own
/// corpus would independently use, only this repo's own pre-ADR-36 history,
/// and that history no longer exists in the corpus either.
///
/// A type that declares an `identity` pattern (RFC-33, MILE-98) decides the
/// number instead: `{type_prefix}-{number}` from the pattern's `number`
/// capture, so a bare `0001-slug.md` is `ADR-0001` and a name the pattern
/// does not match has no identifier.
///
/// A type that declares `identity: {from: name}` (`ADR-112`) is addressed as
/// `{type_prefix}-{name}`: the pointer form, with no number.
pub fn record_id(record: &Record) -> Option<String> {
    if let Some(declared) = &record.identity {
        if let Some(name) = &declared.name {
            return Some(format!("{}-{name}", record.type_prefix));
        }
        return declared
            .number
            .as_ref()
            .map(|n| format!("{}-{n}", record.type_prefix));
    }
    let stem = match record.folder {
        Some(_) => record.identity_stem()?,
        None => record.path.file_stem()?.to_str()?,
    };
    let type_prefix = record.type_prefix.clone();

    let rest = stem.strip_prefix(&format!("{type_prefix}-"))?;
    let number = rest.split_once('-').map_or(rest, |(n, _)| n);
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("{type_prefix}-{number}"))
}

/// Extract reference tokens like `RFC-0001` from a field value that may list
/// several, comma-separated, with trailing annotation in parentheses (e.g.
/// `RFC-0001 (Draft)`). A claim is the reference that begins an entry;
/// everything after it up to the next comma is annotation.
/// Find reference tokens anywhere in a line of prose.
///
/// [`extract_references`] reads the first whitespace token of each
/// comma-separated entry, which is correct for a header value and silently
/// empty for a sentence.
/// `RFC-9's` is a reference to `RFC-9`; `RFC-9a` is not (BUG-39). Only a
/// possessive is stripped, because it is the one suffix that attaches to a
/// reference without changing which record is meant -- anything else is a
/// different identifier.
pub(super) fn strip_possessive(token: &str) -> &str {
    token
        .strip_suffix("'s")
        .or_else(|| token.strip_suffix("\u{2019}s"))
        .unwrap_or(token)
}

/// A record reference like `RFC-9` or `DOC-ADR-2` (a hyphenated type prefix,
/// `parse_record_filename`'s own supported shape) -- every segment before
/// the last is a non-empty, uppercase prefix component, and the last segment
/// is the number. `split_once('-')` here would take only the first hyphen,
/// which rejects a hyphenated prefix outright (`BUG-111`).
///
/// Shares its segment grammar with [`crate::new_record::parse_record_filename`]
/// (`BUG-133`): two independent copies of "is this a valid record identifier"
/// is how they drifted apart once already (`BUG-114`).
///
/// A token is also a reference when it is a name-id type's prefix joined to a
/// name in the name grammar (`CMD-done`, `ADR-112`), for the types the
/// running configuration declares `identity: {from: name}`
/// ([`with_name_id_prefixes`]).
pub(super) fn is_record_reference(token: &str) -> bool {
    use crate::new_record::{is_digit_segment, is_prefix_segment};

    let segments: Vec<&str> = token.split('-').collect();
    let Some((num, prefix_segments)) = segments.split_last() else {
        return false;
    };
    (is_digit_segment(num)
        && !prefix_segments.is_empty()
        && prefix_segments.iter().all(|s| is_prefix_segment(s)))
        || is_name_reference(token)
}

thread_local! {
    /// The prefixes of the types the running configuration declares name ids
    /// for. Set only by [`with_name_id_prefixes`].
    static NAME_ID_PREFIXES: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Whether `id` is a name id (`PREFIX-name`) of a prefix the running
/// configuration declares name ids for.
pub fn is_declared_name_id(id: &str) -> bool {
    is_name_reference(id)
}

fn is_name_reference(token: &str) -> bool {
    NAME_ID_PREFIXES.with(|p| {
        p.borrow().iter().any(|prefix| {
            token
                .strip_prefix(prefix.as_str())
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(crate::document_model::is_name_id)
        })
    })
}

/// Runs `f` with `config`'s name-id type prefixes read as reference prefixes,
/// so a pointer, narrative field or prose naming `CMD-done` is a reference
/// only where a type declares name ids; a configuration declaring none reads
/// exactly the references it always did. Restores the previous set after.
pub fn with_name_id_prefixes<R>(config: &Config, f: impl FnOnce() -> R) -> R {
    with_name_id_prefix_list(config.name_id_prefixes(), f)
}

/// Reads `config`'s name-id prefixes for the rest of this thread's work: the
/// CLI loads one configuration per command, and every index and reference it
/// builds afterwards reads them, inside a rule run or not.
pub fn set_name_id_prefixes(config: &Config) {
    let prefixes = config.name_id_prefixes();
    NAME_ID_PREFIXES.with(|p| *p.borrow_mut() = prefixes);
}

/// [`with_name_id_prefixes`] over prefixes already read from a configuration.
pub fn with_name_id_prefix_list<R>(prefixes: Vec<String>, f: impl FnOnce() -> R) -> R {
    struct Restore(Vec<String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let previous = std::mem::take(&mut self.0);
            NAME_ID_PREFIXES.with(|p| *p.borrow_mut() = previous);
        }
    }
    let previous = NAME_ID_PREFIXES.with(|p| std::mem::replace(&mut *p.borrow_mut(), prefixes));
    let _restore = Restore(previous);
    f()
}

pub(crate) fn scan_references(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    for token in line.split(|c: char| c.is_whitespace() || c == '(' || c == '[') {
        let token = strip_possessive(token.trim_matches(|c: char| {
            !c.is_ascii_alphanumeric() && c != '-' && c != '\'' && c != '\u{2019}'
        }));
        // A quoted reference in prose ('RFC-9') keeps its opening mark through
        // the trim above, which allows quotes so the possessive survives.
        let token = token.trim_matches(['\'', '\u{2019}']);
        if is_record_reference(token) {
            out.push(token.to_string());
        }
    }
    out
}

/// Every record a header field of `record` names, normalized: any field, not
/// only the declared pointer and narrative ones, so a relation field such as
/// supersession is included. What `check --base` uses to find the records a
/// change reaches (`MILE-123`); over-including a record that merely mentions
/// another in a header is safe there, missing one is the defect.
pub fn header_references(record: &Record) -> Vec<crate::values::RecordId> {
    record
        .header
        .fields
        .iter()
        // Split on commas first: `ADR-1,ADR-3` is two references, and as one
        // token neither is recognised.
        .flat_map(|f| f.value.split(',').flat_map(scan_references))
        .map(|r| crate::values::RecordId::new(&r))
        .collect()
}

pub(crate) fn extract_references(value: &str) -> Vec<String> {
    value
        .split(',')
        .filter_map(|entry| {
            let entry = entry.trim();
            let token = entry.split_whitespace().next()?;
            let token = strip_possessive(token.trim_end_matches(['.', ':']));
            is_record_reference(token).then(|| token.to_string())
        })
        .collect()
}

/// The references a declared pointer/narrative field carries, or the
/// `Outcome` its absence means -- the guard chain `pointer_resolution`,
/// `pointer_target_status`, `narrative_field_stale`, and
/// `relation_target_status_undeclared` each independently re-derived before
/// their own per-reference loop. `Unreadable` if the header didn't parse;
/// `Absent` if the field is unwritten, or written but yields no reference
/// (`narrative_field_stale`'s BUG-39 case: prose that extracts nothing is
/// unexamined, not silently present).
pub(super) fn declared_field_references(
    record: &Record,
    field_name: &str,
) -> Result<Vec<String>, Outcome> {
    if record.header.is_unreadable() {
        return Err(Outcome::Unreadable);
    }
    let Some(value) = record.header.get(field_name) else {
        return Err(Outcome::Absent);
    };
    let references = extract_references(value);
    if references.is_empty() {
        return Err(Outcome::Absent);
    }
    Ok(references)
}

/// The walk `pointer_target_status` and `relation_target_status_undeclared`
/// both do before their own, differing judgment of a resolved target's
/// status: resolve the declared field's references, look each up in the
/// index, and name the field that plays the `Status` role for the target's
/// type. A lookup miss is silently skipped in both -- `pointer_resolution`
/// already reports a dangling reference, so this is never that rule's job.
pub(super) fn for_each_resolved_status_target(
    record: &Record,
    field_name: &str,
    config: &Config,
    index: &RecordIndex,
    mut body: impl FnMut(&str, &Record, &str),
) -> Result<(), Outcome> {
    let references = declared_field_references(record, field_name)?;
    for reference in references {
        let Some(target) = index.get(&crate::values::RecordId::new(&reference)) else {
            continue;
        };
        let target_status_field = relation_field_name(
            config,
            &target.record_type,
            crate::config::RelationRole::Status,
        );
        body(&reference, target, target_status_field);
    }
    Ok(())
}

/// The records whose type declares *every* named role's field (resolved via
/// `RecordTypeConfig::relation_field`, `RFC-42`/`ADR-61`), as the rule's
/// candidate slots. A rule needing two fields takes the pair as one
/// candidate, so a record carrying only one of them is eligible and
/// unexamined rather than outside the population.
///
/// Declared means `required_fields` **or** `known_fields`: the latter is
/// documented as the fields a type carries *beyond* the former, so reading it
/// alone silently drops every type that requires the field instead of merely
/// permitting it. `config.pointer-field-not-known` already unions the two.
pub(super) fn declared_slots_for_roles<'a>(
    records: &'a [Record],
    config: &Config,
    roles: &[crate::config::RelationRole],
) -> Vec<&'a Record> {
    let declared_by_type = declared_fields_by_type(config);
    records
        .iter()
        .filter(|record| {
            config
                .record_types
                .get(&record.record_type)
                .is_some_and(|t| {
                    let Some(declared) = declared_by_type.get(&record.record_type) else {
                        return false;
                    };
                    roles
                        .iter()
                        .all(|role| declared.contains(t.relation_field(*role)))
                })
        })
        .collect()
}

/// A declared field's value, or the `Outcome` its absence means (`RFC-40`):
/// `Unreadable` if the header itself didn't parse, `Absent` otherwise.
pub(super) fn declared_value<'a>(record: &'a Record, key: &str) -> Result<&'a str, Outcome> {
    match record.header.read_declared(key) {
        crate::header::FieldRead::Present(value) => Ok(value),
        crate::header::FieldRead::Missing => Err(Outcome::Absent),
        crate::header::FieldRead::Unreadable => Err(Outcome::Unreadable),
    }
}

/// `declared_value`, additionally gated on `record`'s own type declaring
/// `key` at all (`ADR-60`): a type that never declares `Status` is not this
/// rule's business to judge, the same as any other undeclared field --
/// `Status` is adopter vocabulary like every other field `ADR-53` governs,
/// not an engine-reserved one.
pub(super) fn declared_cross_record_value<'a>(
    declared_by_type: &HashMap<String, std::collections::BTreeSet<crate::values::FieldName>>,
    record: &'a Record,
    key: &str,
) -> Result<&'a str, Outcome> {
    let declared = declared_by_type
        .get(&record.record_type)
        .is_some_and(|fields| fields.contains(&crate::values::FieldName::from(key)));
    if !declared {
        return Err(Outcome::Absent);
    }
    declared_value(record, key)
}

/// Shared by `boundary.published-path-reference` and `citation.resolution` so
/// the two rules agree on what counts as a cited identifier.
/// The record-identifier prefixes this repository's configuration declares,
/// longest first so `DOC-ADR` is matched before `ADR`. The type's effective
/// prefix, the same one `urzua new` mints and `check` resolves with.
pub fn declared_prefixes(config: &Config) -> Vec<String> {
    let mut prefixes: Vec<String> = config
        .record_types
        .iter()
        .map(|(name, rt)| {
            rt.prefix
                .clone()
                .unwrap_or_else(|| name.to_ascii_uppercase())
        })
        .collect();
    prefixes.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    prefixes.dedup();
    prefixes
}

/// Every identifier on `line` that is a declared prefix, a hyphen and a
/// number, standing on its own: not the tail of a longer word (`XADR-26`), a
/// URL or path segment (`x.org/ADR-1`) or a snake_case or dotted name, and not
/// run into letters after the number (`ADR-26x`). A trailing `.` is allowed, so
/// `(ADR-1.2)` reports `ADR-1`. An identifier split across lines is not
/// detected: each line is scanned alone.
///
/// Deliberately wider than the evidence collector's structured-marker matcher
/// (`RFC-11` section 3): this answers "was a record cited here at all", prose
/// included, and must never be the matcher that decides a record was realized.
pub(super) fn cited_identifiers(line: &str, prefixes: &[String]) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    'scan: while i < bytes.len() {
        // Not the tail of a word, a hyphenated name, a URL or path segment, a
        // snake_case name or a dotted one: `/`, `_` and `.` join an identifier
        // to what precedes it the way a letter, digit or `-` does.
        let standing_alone = line.is_char_boundary(i)
            && !line[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '/' | '_' | '.'));
        if standing_alone {
            for prefix in prefixes {
                let p = prefix.as_bytes();
                if !bytes[i..].starts_with(p) || bytes.get(i + p.len()) != Some(&b'-') {
                    continue;
                }
                let digits_at = i + p.len() + 1;
                let digits = bytes[digits_at..]
                    .iter()
                    .take_while(|b| b.is_ascii_digit())
                    .count();
                let end = digits_at + digits;
                if digits == 0
                    || line[end..]
                        .chars()
                        .next()
                        .is_some_and(char::is_alphanumeric)
                {
                    continue;
                }
                out.push(line[i..end].to_string());
                i = end;
                continue 'scan;
            }
        }
        i += 1;
    }
    out
}

/// The severity a rule's `field_levels` option declares for `field`
/// (`MILE-140`), or `None` when the rule declared nothing for it, in which
/// case the gate applies the rule-level severity. Exact match on the field
/// name, like every other field comparison (`ADR-57`).
pub(super) fn declared_field_severity(
    config: &Config,
    rule: &str,
    field: &str,
) -> Option<FindingSeverity> {
    // `off` is refused at load, so a loaded config never maps it to `None`.
    config
        .rules
        .get(rule)?
        .field_levels
        .as_ref()?
        .get(field)?
        .severity()
}

/// Record files that exist on disk in a record type's directory but that git
/// does not track, by identifier (`BUG-13`). Discovery reads only tracked and
/// staged files (`ADR-6`), so a reference to one of these resolves to nothing;
/// the file is real, though, and the repair differs from a typo's. The caller
/// supplies it because the rule layer touches no filesystem and no git.
pub type UntrackedRecords = HashMap<crate::values::RecordId, PathBuf>;

/// The variant and message for a reference that resolves to no discovered
/// record (`BUG-13`): `untracked_variant` when the caller found a file for it
/// on disk that git does not track, `missing_variant` when nothing exists.
/// `suffix` ends the message in the rule's own words.
pub(super) fn unresolved_reference(
    field: &str,
    reference: &str,
    untracked: &UntrackedRecords,
    (missing_variant, untracked_variant): (&'static str, &'static str),
    suffix: &str,
) -> (&'static str, String) {
    match untracked.get(&crate::values::RecordId::new(reference)) {
        Some(path) => (
            untracked_variant,
            format!(
                "{field}: {reference} resolves to {}, which exists on disk but is not tracked by git, so discovery does not see it{suffix}",
                path.display()
            ),
        ),
        None => (
            missing_variant,
            format!("{field}: {reference} does not resolve to any discovered record{suffix}"),
        ),
    }
}
