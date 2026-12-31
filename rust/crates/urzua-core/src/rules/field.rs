use super::*;

/// Rule 3 (Phase 6): a required field's *quality*, not just its presence.
/// `header.required-fields` only asks "is the key there"; a field holding
/// unedited template text or an explicit pending marker passes that check
/// and still isn't a real value. Blank is reported here too (redundantly
/// with Rule 1) so this rule's own report is self-contained.
/// Split out of `field.quality` (BUG-38). A required field marked `Pending`
/// says someone decided the work is unfinished; a `Blank` one says someone
/// forgot. A repository that does not declare this rule is not told about its
/// own deliberate markers, which is the right default -- it wrote them.
pub fn field_pending(records: &[Record], config: &Config) -> (RuleExecution, Vec<Finding>) {
    let required_by_type = required_fields_by_type(config);
    let required_by_type = &required_by_type;
    let statuses = statuses_by_type(config);
    const RULE_ID: &str = RULE_FIELD_PENDING;
    let mut findings = Vec::new();
    let pending_until_required = config
        .rules
        .get(RULE_ID)
        .and_then(|s| s.pending_until_required)
        .unwrap_or(false);

    // Same population as `field.quality`: one declared slot per required field.
    let slots = field_slots(records, required_by_type);

    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |(record, _)| *record,
        |(record, field)| {
            // Unreadable, not absent -- the same reason as `field.quality`.
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            let declared = statuses.get(&record.record_type);
            // `MILE-169`: pending is a legitimate state until the record
            // reaches a status that requires the field. The slot stays
            // eligible and goes unexamined, so the gap is disclosed.
            if pending_until_required
                && declared.is_some_and(|d| {
                    let status_field = relation_field_name(
                        config,
                        &record.record_type,
                        crate::config::RelationRole::Status,
                    );
                    let status = record.header.get(status_field).unwrap_or_default();
                    let named = d.require.iter().any(|r| r.fields.contains(field));
                    let value = |f: &str| record.header.get(f).map(str::to_string);
                    named
                        && !d
                            .required_for(status, &value)
                            .iter()
                            .any(|t| t.field == field.as_str())
                })
            {
                return Outcome::Absent;
            }
            if !holds_declared_value(config, record, field.as_str())
                && classify_with(record.header.get(field.as_str()), declared) == FieldState::Pending
            {
                let declared_severity = declared_field_severity(config, RULE_ID, field.as_str());
                findings.push(
                    Finding::new(
                        RULE_ID,
                        declared_severity.unwrap_or(FindingSeverity::Warning),
                        record.path.clone(),
                        ActionSource::new("field-pending").field(field.as_str()),
                        format!("field '{field}' is marked pending -- work declared unfinished"),
                    )
                    .declared_opt(declared_severity),
                );
            }
            Outcome::Examined
        },
    );

    (
        RuleExecution::ran(RULE_ID, population, examined_records),
        findings,
    )
}

/// A declared field whose value carries leading or trailing whitespace.
///
/// Every other rule compares a value exactly (`ADR-57`), so `"Superseded   "`
/// is not `Superseded` and a status rule configured to report it stays silent.
/// Trimming inside those rules would paper over it; this reports it instead --
/// the split `yamllint` makes between formatting and meaning.
///
/// YAML trims an unquoted scalar, so it takes a quoted value to carry the
/// space this far.
pub fn field_untrimmed_value(records: &[Record], config: &Config) -> (RuleExecution, Vec<Finding>) {
    let declared_by_type = declared_fields_by_type(config);
    let declared_by_type = &declared_by_type;
    const RULE_ID: &str = RULE_FIELD_UNTRIMMED_VALUE;
    let mut findings = Vec::new();

    let slots = field_slots(records, declared_by_type);

    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |(record, _)| *record,
        |(record, field)| {
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            let Some(value) = record.header.get(field.as_str()) else {
                return Outcome::Absent;
            };
            if value != value.trim() {
                findings.push(Finding::new(
                    RULE_ID,
                    FindingSeverity::Warning,
                    record.path.clone(),
                    ActionSource::new("untrimmed-value").field(field.as_str()).text(value.trim()),
                    format!(
                        "field '{field}' is {value:?} -- the surrounding whitespace is part of the value, so any exact comparison against '{}' fails",
                        value.trim()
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

/// A field value outside the vocabulary its type declares in `field_values`
/// (`MILE-248`). One slot per vocabulary field; a missing or blank value is
/// eligible and not examined, since presence and quality are other rules'.
pub fn field_value_not_declared(
    records: &[Record],
    config: &Config,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_FIELD_VALUE_NOT_DECLARED;
    let vocab_by_type: HashMap<String, Vec<&String>> = config
        .record_types
        .iter()
        .filter_map(|(name, t)| {
            t.field_values
                .as_ref()
                .map(|m| (name.clone(), m.keys().collect()))
        })
        .collect();
    let mut findings = Vec::new();
    let slots = field_slots(records, &vocab_by_type);
    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |(record, _)| *record,
        |(record, field)| {
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            let value = match record.header.get(field.as_str()) {
                Some(v) if crate::field_values::elements(v).next().is_some() => v,
                _ => return Outcome::Absent,
            };
            let allowed = config.record_types[&record.record_type]
                .field_vocabulary(field)
                .unwrap_or_default();
            let outside = crate::field_values::undeclared(allowed, value);
            if !outside.is_empty() {
                findings.push(Finding::new(
                    RULE_ID,
                    FindingSeverity::Error,
                    record.path.clone(),
                    ActionSource::new("field-value-not-declared").field(field.as_str()),
                    format!(
                        "field '{field}' holds '{}', which is not declared for type '{}' (allowed: {})",
                        outside.join("', '"),
                        record.record_type,
                        allowed.join(", ")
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

/// A field value breaking the `pattern`, `forbid_pattern` or `max_length` its
/// type declares in `field_formats` (`MILE-381`). One slot per declared field;
/// a missing, blank, placeholder or pending value is eligible and not examined,
/// since `field.quality` and `field.pending` judge it.
pub fn field_value_format(records: &[Record], config: &Config) -> (RuleExecution, Vec<Finding>) {
    use crate::field_formats::Breach;
    const RULE_ID: &str = RULE_FIELD_VALUE_FORMAT;
    let formats_by_type: HashMap<String, Vec<&String>> = config
        .record_types
        .iter()
        .filter_map(|(name, t)| {
            t.field_formats
                .as_ref()
                .map(|m| (name.clone(), m.keys().collect()))
        })
        .collect();
    let statuses = statuses_by_type(config);
    let mut findings = Vec::new();
    let slots = field_slots(records, &formats_by_type);
    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |(record, _)| *record,
        |(record, field)| {
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            let value = record.header.get(field.as_str());
            let Some(value) = value.filter(|_| {
                holds_declared_value(config, record, field.as_str())
                    || classify_with(value, statuses.get(&record.record_type))
                        == FieldState::Present
            }) else {
                return Outcome::Absent;
            };
            let Some(format) = config.record_types[&record.record_type].field_format(field) else {
                return Outcome::Absent;
            };
            let mut broken: Vec<(Breach, Vec<&str>)> = Vec::new();
            for element in format.units(value) {
                for breach in format.breaches(element) {
                    match broken
                        .iter_mut()
                        .find(|(b, _)| std::mem::discriminant(b) == std::mem::discriminant(&breach))
                    {
                        Some((_, els)) => els.push(element),
                        None => broken.push((breach, vec![element])),
                    }
                }
            }
            for (breach, elements) in broken {
                let kind = match breach {
                    Breach::Pattern(_) => "pattern",
                    Breach::ForbidPattern(_) => "forbid_pattern",
                    Breach::MaxLength { .. } => "max_length",
                };
                let identity: Vec<String> = elements
                    .iter()
                    .map(|e| format!("{field} {kind} {e}"))
                    .collect();
                let held = elements
                    .iter()
                    .map(|e| shorten(e))
                    .collect::<Vec<_>>()
                    .join("', '");
                let why = match breach {
                    Breach::Pattern(p) => format!("which does not match `pattern` '{p}'"),
                    Breach::ForbidPattern(p) => format!("which matches `forbid_pattern` '{p}'"),
                    Breach::MaxLength { limit, .. } => {
                        let lengths = elements
                            .iter()
                            .map(|e| e.chars().count().to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("{lengths} characters long, over `max_length` {limit}")
                    }
                };
                findings.push(
                    Finding::new(
                        RULE_ID,
                        FindingSeverity::Error,
                        record.path.clone(),
                        ActionSource::new("field-value-format").field(field.as_str()),
                        format!(
                            "field '{field}' holds '{held}', {why} declared in `field_formats.{field}` for type '{}'",
                            record.record_type
                        ),
                    )
                    .known_by(identity),
                );
            }
            Outcome::Examined
        },
    );
    (
        RuleExecution::ran(RULE_ID, population, examined_records),
        findings,
    )
}

/// A long value cut to its first 60 characters, so a finding stays readable.
fn shorten(value: &str) -> String {
    const KEEP: usize = 60;
    match value.char_indices().nth(KEEP) {
        Some((end, _)) => format!("{}...", &value[..end]),
        None => value.to_string(),
    }
}

/// Characters YAML reserves as scalar indicators: a plain (unquoted) scalar
/// cannot begin with one. `BUG-18` found `@` doing exactly this to every
/// hand-typed `Author`/`Deciders` value -- decorative, forcing a quoting
/// workaround for a character that carried no meaning anywhere in this
/// codebase. Deliberately excludes backtick: this rule's own first run
/// found nine `Subject` values quoted only because they open with a
/// backtick-quoted command name -- meaningful Markdown, not decoration, so
/// including it would make the rule permanently noisy on legitimate content
/// rather than catching the next `BUG-18`. Also excludes `:`, `-`, `#`,
/// which YAML only treats as indicators in specific positions and would
/// false-positive on ordinary prose-like values.
const RESERVED_LEADING_CHARS: &[char] = &['@', '*', '&', '!', '%', '|', '>'];

/// A declared field's value starting with a reserved YAML indicator
/// character (`BUG-18`'s defect class, generalized past `Author`/`Deciders`):
/// the character forces quoting to parse at all, and a hand-typed value only
/// needs that quoting *because* the character is there. This does not assert
/// the character is meaningless -- only that it costs a reader nothing to
/// confirm, the same way `BUG-18`'s investigation had to grep the whole
/// codebase by hand to learn `@` was decorative before removing it. Distinct
/// from `BUG-12`'s defect (an *unquoted* reserved character breaking the
/// header's own parse, surfaced reactively via the real YAML error): this
/// rule only ever examines a value the header already parsed successfully.
pub fn field_leading_reserved_indicator(
    records: &[Record],
    config: &Config,
) -> (RuleExecution, Vec<Finding>) {
    let declared_by_type = declared_fields_by_type(config);
    let declared_by_type = &declared_by_type;
    const RULE_ID: &str = RULE_FIELD_LEADING_RESERVED_INDICATOR;
    let mut findings = Vec::new();

    let slots = field_slots(records, declared_by_type);

    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |(record, _)| *record,
        |(record, field)| {
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            let Some(value) = record.header.get(field.as_str()) else {
                return Outcome::Absent;
            };
            if let Some(first) = value.chars().next() {
                if RESERVED_LEADING_CHARS.contains(&first) {
                    findings.push(Finding::new(
                        RULE_ID,
                        FindingSeverity::Warning,
                        record.path.clone(),
                        ActionSource::new("leading-reserved-indicator").field(field.as_str()),
                        format!(
                            "field '{field}' is {value:?} -- it needs quoting only because it starts with '{first}', a reserved YAML indicator character; confirm the character is meaningful, or drop it (BUG-18)"
                        ),
                    ));
                }
            }
            Outcome::Examined
        },
    );

    (
        RuleExecution::ran(RULE_ID, population, examined_records),
        findings,
    )
}

/// Whether `field` holds a value its type declares for that field (its
/// `field_values`, or `statuses.values` in the status field), so the engine's
/// built-in placeholder and pending words do not apply to it: a status named
/// `Todo` is a real value. A value the type also lists in its own
/// `statuses.placeholders` or `statuses.pending` is not exempt, since what the
/// type writes explicitly wins over the inference from its value list.
fn holds_declared_value(config: &Config, record: &Record, field: &str) -> bool {
    let Some(type_config) = config.record_types.get(&record.record_type) else {
        return false;
    };
    let Some(value) = record.header.get(field) else {
        return false;
    };
    let in_field_values = type_config.field_vocabulary(field).is_some_and(|allowed| {
        crate::field_values::elements(value).next().is_some()
            && crate::field_values::undeclared(allowed, value).is_empty()
    });
    let status_field = relation_field_name(
        config,
        &record.record_type,
        crate::config::RelationRole::Status,
    );
    let decl = type_config.status_decl();
    let declared = in_field_values
        || (field == status_field && decl.as_ref().is_some_and(|d| d.declares(value.trim())));
    declared
        && !crate::field_state::vocabularies_of(value, decl.as_ref())
            .iter()
            .any(|(_, listed_by_type)| *listed_by_type)
}

/// The state `field.quality` judges `field` of `record` to be in: against the
/// type's template when `from_templates` (`BUG-22`), by the compiled-in tokens
/// otherwise. Shared with `urzua migrate schema --report`, so the preview and
/// the rule cannot disagree.
pub fn classify_quality_field(
    record: &Record,
    field: &str,
    from_templates: bool,
    templates: &crate::new_record::TemplateValues,
    statuses: &HashMap<String, crate::status_model::StatusDecl>,
) -> FieldState {
    let value = record.header.get(field);
    if from_templates {
        crate::field_state::classify_against_template(
            value,
            templates
                .get(&record.record_type)
                .and_then(|t| t.get(field))
                .map(String::as_str),
            statuses.get(&record.record_type),
        )
    } else {
        crate::field_state::classify_placeholders(value, statuses.get(&record.record_type))
    }
}

pub fn field_quality(
    records: &[Record],
    config: &Config,
    templates: &crate::new_record::TemplateValues,
) -> (RuleExecution, Vec<Finding>) {
    let required_by_type = required_fields_by_type(config);
    let statuses = statuses_by_type(config);
    // `BUG-22`: the template is the placeholder vocabulary when declared.
    let from_templates = config
        .rule_opts::<FieldQualityOpts>(RULE_FIELD_QUALITY)
        .template_placeholders;
    let required_by_type = &required_by_type;
    const RULE_ID: &str = RULE_FIELD_QUALITY;
    let mut findings = Vec::new();

    // The population is the declared slot: one `(record, required field)` pair
    // per field the record's *type* declares. Built here, before the rule runs,
    // so `eligible` is this list's length and cannot disagree with what the
    // body does. It is far larger than the record count and always was
    // (`BUG-40`); the unit is what makes that legible rather than alarming.
    let slots = field_slots(records, required_by_type);

    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |(record, _)| *record,
        |(record, field)| {
            // Unreadable, not absent: the header did not parse, so this slot
            // has no value to classify. Calling it Blank reports something
            // untrue about a file that may well set the field, and a rule whose
            // `examined` can never fall short of `eligible` can never be caught
            // not looking (ADR-55). `header.required-fields` reports the parse
            // error itself, once per record rather than once per slot.
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            if holds_declared_value(config, record, field.as_str()) {
                return Outcome::Examined;
            }
            let state = classify_quality_field(
                record,
                field.as_str(),
                from_templates,
                templates,
                &statuses,
            );
            // `Pending` is `field.pending`'s subject, not this rule's: it means
            // someone declared the work unfinished, where Blank and Placeholder
            // mean someone forgot. One rule carries one declared level, so
            // keeping both here left no setting that was correct (BUG-38).
            if matches!(state, FieldState::Blank | FieldState::Placeholder) {
                let declared_severity = declared_field_severity(config, RULE_ID, field.as_str());
                let allowed = (state == FieldState::Blank)
                    .then(|| {
                        config.record_types[&record.record_type].field_vocabulary(field.as_str())
                    })
                    .flatten();
                let message = if state == FieldState::Blank {
                    format!(
                        "field '{field}' is {}",
                        crate::field_values::no_value_text(
                            record.header.get(field.as_str()).is_none(),
                            allowed
                        )
                    )
                } else {
                    format!("field '{field}' is {state:?} -- not a real, present value")
                };
                let source = ActionSource::new("field-quality")
                    .field(field.as_str())
                    .list_if(allowed.map(|a| a.iter().cloned()));
                findings.push(
                    Finding::new(
                        RULE_ID,
                        declared_severity.unwrap_or(FindingSeverity::Error),
                        record.path.clone(),
                        source,
                        message,
                    )
                    .declared_opt(declared_severity),
                );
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

    /// A status value the type declares is a real value in the
    /// status field, though `todo` is in both default vocabularies; the same
    /// word in a field that declares no values is still reported.
    #[test]
    fn a_declared_status_value_is_not_a_placeholder_or_pending_in_that_field() {
        let yaml = "schema_version: 2\nrecord_types:\n  task:\n    dir: docs/tasks\n    header_shape: yaml-frontmatter\n    required_fields: [Status, Next]\n    statuses:\n      values: [Todo, InProgress, Done]\n      initial: [Todo]\n      transitions:\n        Todo: [InProgress]\n        InProgress: [Done]\n";
        let config = crate::config::parse(yaml).unwrap();
        let record = Record::parse_with_shape_and_prefix(
            PathBuf::from("docs/tasks/TASK-1-x.md"),
            "task".to_string(),
            "---\nStatus: Todo\nNext: Todo\n---\n# 1 - X\n",
            crate::header::HeaderShape::YamlFrontmatter,
            "TASK".to_string(),
        );
        let templates = crate::new_record::TemplateValues::new();
        let (_, quality) = field_quality(std::slice::from_ref(&record), &config, &templates);
        let (_, pending) = field_pending(std::slice::from_ref(&record), &config);
        let fields = |f: &[Finding]| -> Vec<String> {
            f.iter()
                .map(|f| f.message.split('\'').nth(1).unwrap_or_default().to_string())
                .collect()
        };
        assert_eq!(fields(&quality), ["Next"], "{quality:?}");
        assert!(
            !fields(&pending).contains(&"Status".to_string()),
            "{pending:?}"
        );
    }

    /// A type that lists its own declared status in its own `statuses.pending`
    /// keeps that rule: the explicit list wins over the declared-value exemption.
    #[test]
    fn a_status_the_type_lists_as_pending_is_still_reported_pending() {
        let yaml = "schema_version: 2\nrecord_types:\n  task:\n    dir: docs/tasks\n    header_shape: yaml-frontmatter\n    required_fields: [Status]\n    statuses:\n      values: [Draft, Blocked, Done]\n      pending: [Blocked]\n";
        let config = crate::config::parse(yaml).unwrap();
        let record = Record::parse_with_shape_and_prefix(
            PathBuf::from("docs/tasks/TASK-1-x.md"),
            "task".to_string(),
            "---\nStatus: Blocked\n---\n# 1 - X\n",
            crate::header::HeaderShape::YamlFrontmatter,
            "TASK".to_string(),
        );
        let (_, pending) = field_pending(std::slice::from_ref(&record), &config);
        assert_eq!(pending.len(), 1, "{pending:?}");
    }

    /// The same for an explicit `statuses.placeholders` entry.
    #[test]
    fn a_status_the_type_lists_as_a_placeholder_is_still_reported() {
        let yaml = "schema_version: 2\nrecord_types:\n  task:\n    dir: docs/tasks\n    header_shape: yaml-frontmatter\n    required_fields: [Status]\n    statuses:\n      values: [Draft, Done]\n      placeholders: [Draft]\n";
        let config = crate::config::parse(yaml).unwrap();
        let record = Record::parse_with_shape_and_prefix(
            PathBuf::from("docs/tasks/TASK-1-x.md"),
            "task".to_string(),
            "---\nStatus: Draft\n---\n# 1 - X\n",
            crate::header::HeaderShape::YamlFrontmatter,
            "TASK".to_string(),
        );
        let templates = crate::new_record::TemplateValues::new();
        let (_, quality) = field_quality(std::slice::from_ref(&record), &config, &templates);
        assert_eq!(quality.len(), 1, "{quality:?}");
    }

    /// BUG-65: a type that declares its pending vocabulary is judged by whole
    /// values; a value merely mentioning the word is a real value.
    #[test]
    fn a_declared_pending_vocabulary_matches_whole_values_observed_failing() {
        let yaml = "schema_version: 2\nrecord_types:\n  bug:\n    dir: docs/bugs\n    header_shape: yaml-frontmatter\n    required_fields: [Status, Regression-test]\n    statuses:\n      values: [Open, Fixed]\n      pending: [\"not yet written\"]\n";
        let config = crate::config::parse(yaml).unwrap();
        let mk = |v: &str| {
            Record::parse_with_shape_and_prefix(
                PathBuf::from("docs/bugs/BUG-1-x.md"),
                "bug".to_string(),
                &format!("---\nStatus: Open\nRegression-test: \"{v}\"\n---\n# 1 - X\n"),
                crate::header::HeaderShape::YamlFrontmatter,
                "BUG".to_string(),
            )
        };
        let (_, findings) = field_pending(&[mk("Not yet written")], &config);
        assert_eq!(
            findings.len(),
            1,
            "a declared whole value is pending: {findings:?}"
        );
        let (_, findings) =
            field_pending(&[mk("a_pending_field_belongs_to_field_pending")], &config);
        assert!(
            findings.is_empty(),
            "a mere mention is a real value: {findings:?}"
        );
        let (_, findings) = field_pending(&[mk("Pending review")], &config);
        assert!(
            findings.is_empty(),
            "the declared vocabulary replaces the token: {findings:?}"
        );
    }

    /// `MILE-169`: with `pending_until_required: true`, a pending value in a
    /// field the type's `statuses.require` ties to certain statuses is not
    /// reported until the record reaches one of them.
    fn deferral_config(option: &str) -> Config {
        let yaml = format!(
            "schema_version: 2\nrules:\n  field.pending:\n    level: warn\n{option}record_types:\n  bug:\n    dir: docs/bugs\n    header_shape: yaml-frontmatter\n    required_fields: [Status, Regression-test, Owner]\n    statuses:\n      values: [Open, Fixed]\n      pending: [\"not yet written\", {{pattern: '(?i)^planned:'}}]\n      require:\n        - {{when: [Fixed], fields: [Regression-test]}}\n"
        );
        crate::config::parse(&yaml).expect("the fixture config loads")
    }

    fn bug(status: &str, test: &str, owner: &str) -> Record {
        Record::parse_with_shape_and_prefix(
            PathBuf::from("docs/bugs/BUG-1-x.md"),
            "bug".to_string(),
            &format!("---\nStatus: {status}\nRegression-test: \"{test}\"\nOwner: \"{owner}\"\n---\n# 1 - X\n"),
            crate::header::HeaderShape::YamlFrontmatter,
            "BUG".to_string(),
        )
    }

    #[test]
    fn pending_is_legitimate_until_the_required_status_observed_failing() {
        let config = deferral_config("    pending_until_required: true\n");
        let open = bug("Open", "planned: later", "not yet written");
        let fixed = bug("Fixed", "planned: later", "real");
        let (exec, findings) = field_pending(&[open, fixed], &config);
        // Open: Regression-test deferred; Owner is named by no `require`, so it
        // keeps today's behaviour. Fixed: Regression-test reported.
        let msgs: Vec<_> = findings.iter().map(|f| f.message.clone()).collect();
        assert_eq!(findings.len(), 2, "{msgs:?}");
        assert!(msgs.iter().any(|m| m.contains("'Owner'")), "{msgs:?}");
        assert!(
            msgs.iter().any(|m| m.contains("'Regression-test'")),
            "{msgs:?}"
        );
        // The deferred slot stays eligible and is not examined.
        let pop = exec.population.expect("population");
        assert_eq!((pop.eligible(), pop.examined()), (6, 5));
    }

    #[test]
    fn without_the_option_pending_is_reported_at_every_status() {
        for option in ["", "    pending_until_required: false\n"] {
            let config = deferral_config(option);
            let (_, findings) = field_pending(&[bug("Open", "planned: later", "x")], &config);
            assert_eq!(findings.len(), 1, "{findings:?}");
        }
    }

    #[test]
    fn the_option_is_refused_on_any_other_rule() {
        let yaml = "schema_version: 2\nrules:\n  field.quality:\n    level: warn\n    pending_until_required: true\nrecord_types:\n  bug:\n    dir: docs/bugs\n    required_fields: [Status]\n";
        let err = crate::config::parse(yaml).unwrap_err().to_string();
        assert!(err.contains("pending_until_required"), "{err}");
    }

    #[test]
    fn a_type_declaring_no_pending_vocabulary_keeps_the_substring_match() {
        let config = config_for_required(vec![("bug", vec!["Status"])]);
        let r = record(
            "docs/bugs/BUG-1-x.md",
            "bug",
            "---\nStatus: Pending review\n---\n",
        );
        let (_, findings) = field_pending(&[r], &config);
        assert_eq!(findings.len(), 1, "{findings:?}");
    }

    #[test]
    fn a_slot_behind_an_unparsed_header_is_not_judged_and_not_reported_on() {
        // The record plainly sets `Status`, and the header does not parse, so
        // the rule cannot read either slot. Calling both Blank reports
        // something untrue about the file, and pinning `examined` to `eligible`
        // makes the rule invisible to the one check ADR-55 asks for: a rule
        // whose population can never show a gap can never be caught not
        // looking. `header.required-fields` reports the parse error itself.
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nStatus: Accepted\n  Date  :: nope\n---\n",
        );
        let config = config_for_required(vec![("adr", vec!["Status", "Date"])]);

        let (exec, findings) = field_quality(&[r.clone()], &config, &Default::default());
        let population = exec.population.expect("the rule carries a population");
        assert_eq!(
            (population.eligible(), population.examined()),
            (2, 0),
            "both declared slots are unreadable, not judged"
        );
        assert!(
            findings.is_empty(),
            "no finding about a slot the rule could not read: {findings:?}"
        );

        let (exec, findings) = field_pending(&[r], &config);
        let population = exec.population.expect("the rule carries a population");
        assert_eq!((population.eligible(), population.examined()), (2, 0));
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_value_with_trailing_whitespace_is_reported_observed_failing() {
        let r = Record::parse_with_shape_and_prefix(
            PathBuf::from("docs/adr/ADR-1-x.md"),
            "adr".to_string(),
            "---\nStatus: \"Superseded   \"\n---\n# 1 — X\n",
            crate::header::HeaderShape::YamlFrontmatter,
            "ADR".to_string(),
        );
        let config = config_for_required(vec![("adr", vec!["Status"])]);

        let (exec, findings) = field_untrimmed_value(&[r], &config);
        assert_eq!(examined(&exec), 1, "the slot is written, so it is judged");
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("Superseded"));
    }

    /// The declared-field set `field_untrimmed_value` iterates
    /// (`declared_fields_by_type`) is a `BTreeSet`, not a `HashSet` -- two
    /// untrimmed fields on one record must report in the same order every
    /// run, not whichever order a randomized hasher seed happened to yield.
    #[test]
    fn two_untrimmed_fields_report_in_a_deterministic_order_observed_failing() {
        let r = Record::parse_with_shape_and_prefix(
            PathBuf::from("docs/adr/ADR-1-x.md"),
            "adr".to_string(),
            "---\nZeta: \"z   \"\nAlpha: \"a   \"\n---\n# 1 — X\n",
            crate::header::HeaderShape::YamlFrontmatter,
            "ADR".to_string(),
        );
        let config = config_for_required(vec![("adr", vec!["Zeta", "Alpha"])]);

        let (_, findings) = field_untrimmed_value(&[r], &config);
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert!(
            findings[0].message.contains("Alpha") && findings[1].message.contains("Zeta"),
            "findings must report in a fixed (sorted) order regardless of declaration order: {findings:?}"
        );
    }

    #[test]
    fn a_clean_value_is_not_reported_as_untrimmed() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nStatus: Superseded\n---\n",
        );
        let config = config_for_required(vec![("adr", vec!["Status"])]);
        let (exec, findings) = field_untrimmed_value(&[r], &config);
        assert_eq!(examined(&exec), 1);
        assert!(findings.is_empty(), "{findings:?}");
    }

    /// `BUG-18`: a hand-typed `Author: '@beauwilliams'` only needs quoting
    /// because of the decorative `@` -- the same defect this rule generalizes
    /// past `Author`/`Deciders` to any declared field.
    #[test]
    fn a_value_starting_with_a_reserved_yaml_indicator_is_reported_observed_failing() {
        let r = Record::parse_with_shape_and_prefix(
            PathBuf::from("docs/adr/ADR-1-x.md"),
            "adr".to_string(),
            "---\nAuthor: '@beauwilliams'\n---\n# 1 — X\n",
            crate::header::HeaderShape::YamlFrontmatter,
            "ADR".to_string(),
        );
        let config = config_for_required(vec![("adr", vec!["Author"])]);

        let (exec, findings) = field_leading_reserved_indicator(&[r], &config);
        assert_eq!(examined(&exec), 1, "the slot is written, so it is judged");
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains('@'));
        assert!(findings[0].message.contains("BUG-18"));
    }

    #[test]
    fn a_value_with_no_reserved_leading_character_is_not_reported() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nAuthor: beauwilliams\n---\n",
        );
        let config = config_for_required(vec![("adr", vec!["Author"])]);
        let (exec, findings) = field_leading_reserved_indicator(&[r], &config);
        assert_eq!(examined(&exec), 1);
        assert!(findings.is_empty(), "{findings:?}");
    }

    /// An em dash, this corpus's own "no value" convention, must not be
    /// mistaken for a reserved indicator -- it isn't one, and `—` is a
    /// deliberate, common, legitimate value across many declared fields.
    #[test]
    fn the_no_value_em_dash_sentinel_is_not_reported() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nSupersedes / Superseded-by: —\n---\n",
        );
        let config = config_for_required(vec![("adr", vec!["Supersedes / Superseded-by"])]);
        let (_, findings) = field_leading_reserved_indicator(&[r], &config);
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_status_carrying_whitespace_does_not_silently_match_and_is_reported() {
        // ADR-57 compares exactly, so "Superseded   " is not Superseded and the
        // status rule is right to stay silent. Trimming inside it would paper
        // over a value the author did not write; field.untrimmed-value reports
        // the whitespace instead, which is where the adopter can act on it.
        let yaml = |path: &str, content: &str| {
            Record::parse_with_shape_and_prefix(
                PathBuf::from(path),
                "adr".to_string(),
                content,
                crate::header::HeaderShape::YamlFrontmatter,
                "ADR".to_string(),
            )
        };
        let target = yaml(
            "docs/adr/ADR-1-x.md",
            "---\nStatus: \"Superseded   \"\n---\n# 1 — X\n",
        );
        let source = yaml(
            "docs/adr/ADR-2-y.md",
            "---\nDerives-from: ADR-1\n---\n# 2 — Y\n",
        );
        let config = config_with_types(vec![(
            "adr",
            type_config_pointer(&["Status"], None, Some(&["Derives-from"]), Some(&[])),
        )]);

        let target_status_records = [target.clone(), source];
        let (_, status_findings) = pointer_target_status(
            &target_status_records,
            &config,
            &["Superseded".to_string()],
            None,
            &build_normalized_index(&target_status_records),
        );
        assert!(
            status_findings.is_empty(),
            "the value is not that status: {status_findings:?}"
        );

        let (_, whitespace) = field_untrimmed_value(&[target], &config);
        assert_eq!(
            whitespace.len(),
            1,
            "and the whitespace must be reported, or nothing tells the author"
        );
    }

    #[test]
    fn field_quality_flags_placeholder_not_just_absence() {
        // A field present per Rule 1 (the key exists) but never actually
        // filled in -- Rule 1 alone would pass this record.
        let r = record("docs/adr/0001-x.md", "adr", "---\nAuthor: name\n---\n");
        let config = config_for_required(vec![("adr", vec!["Author"])]);

        let (exec, findings) = field_quality(&[r], &config, &Default::default());
        assert_eq!(examined(&exec), 1);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("Placeholder"));
    }

    /// `BUG-125`: a rule's silence about an unreadable header must not depend
    /// on `header.required-fields` being separately enabled to disclose it --
    /// a pairing `ADR-53` never guarantees. Each rule's own `Population`
    /// discloses `unreadable` on its own, regardless of what else is enabled.
    #[test]
    fn field_quality_discloses_unreadable_on_its_own_observed_failing() {
        let r = record("docs/adr/0001-x.md", "adr", "this is not a header at all");
        let config = config_for_required(vec![("adr", vec!["Status"])]);

        let (exec, findings) = field_quality(&[r], &config, &Default::default());
        assert_eq!(examined(&exec), 0, "{exec:?}");
        assert_eq!(unreadable(&exec), 1, "{exec:?}");
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_pending_field_belongs_to_field_pending_not_field_quality() {
        // BUG-38, observed on this repo's own corpus: `field.quality` held both
        // states, so a repository declaring it `error` had a deliberate
        // `Pending` marker block CI, and declaring it `warn` stopped a genuinely
        // blank required field from blocking. No setting was correct.
        let r = record("docs/adr/0001-x.md", "adr", "---\nDeciders: Pending\n---\n");
        let config = config_for_required(vec![("adr", vec!["Deciders"])]);

        let (_, quality) = field_quality(std::slice::from_ref(&r), &config, &Default::default());
        assert!(quality.is_empty(), "{quality:?}");

        let (_, pending) = field_pending(std::slice::from_ref(&r), &config);
        assert_eq!(pending.len(), 1);
        assert!(pending[0].message.contains("pending"));

        // The forgotten case stays with field.quality, and field.pending
        // must not claim it.
        let blank = record("docs/adr/0002-y.md", "adr", "---\nDeciders:\n---\n");
        let (_, q2) = field_quality(std::slice::from_ref(&blank), &config, &Default::default());
        assert_eq!(q2.len(), 1);
        assert_eq!(q2[0].severity, FindingSeverity::Error);
        let (_, p2) = field_pending(&[blank], &config);
        assert!(p2.is_empty(), "{p2:?}");
    }

    #[test]
    fn field_quality_passes_a_real_value() {
        let r = record("docs/adr/0001-x.md", "adr", "---\nAuthor: someone\n---\n");
        let config = config_for_required(vec![("adr", vec!["Author"])]);

        let (_, findings) = field_quality(&[r], &config, &Default::default());
        assert!(findings.is_empty(), "unexpected findings: {findings:?}");
    }

    #[test]
    fn field_quality_flags_a_retired_placeholder_as_an_error() {
        // BUG-5: (project lead) used to be this project's own placeholder
        // convention and classified as Present -- field.quality never had a
        // chance to catch a regression back to it (the ADR-38 incident).
        let r = record(
            "docs/adr/0001-x.md",
            "adr",
            "---\nAuthor: (project lead)\n---\n",
        );
        let config = config_for_required(vec![("adr", vec!["Author"])]);

        let (_, findings) = field_quality(&[r], &config, &Default::default());
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, FindingSeverity::Error);
    }

    /// `ADR-50`: a `header_shape: none` type has nowhere for a header to be,
    /// so `is_unreadable()` is always true for it by construction -- not a
    /// parse failure. `header_required_fields`'s own record-scoped loop and
    /// `migrate::schema_report` (`BUG-137`) both gate on `has_no_header()`
    /// before checking `is_unreadable()`; `field_quality`'s population loop
    /// did not.
    #[test]
    fn a_header_none_type_is_out_of_scope_not_unreadable_for_field_quality_observed_failing() {
        let r = record("code/src.rs", "code", "fn main() {}\n");
        let config = config_with_types(vec![(
            "code",
            crate::config::RecordTypeConfig {
                exclude_files: Vec::new(),
                required_fields: vec!["Reviewers".to_string()],
                ..type_config_with_shape(crate::header::HeaderShape::None)
            },
        )]);

        let (exec, findings) = field_quality(&[r], &config, &Default::default());
        let population = exec
            .population
            .expect("the rule must state what it was handed");
        assert_eq!(
            (population.examined(), population.unreadable(), population.out_of_scope()),
            (0, 0, 1),
            "a header-less type's declared field is never examinable, but it is not a parse failure either: {population:?}"
        );
        assert!(findings.is_empty(), "{findings:?}");
    }

    /// Same gap, `field_pending`'s own population loop.
    #[test]
    fn a_header_none_type_is_out_of_scope_not_unreadable_for_field_pending_observed_failing() {
        let r = record("code/src.rs", "code", "fn main() {}\n");
        let config = config_with_types(vec![(
            "code",
            crate::config::RecordTypeConfig {
                exclude_files: Vec::new(),
                required_fields: vec!["Reviewers".to_string()],
                ..type_config_with_shape(crate::header::HeaderShape::None)
            },
        )]);

        let (exec, findings) = field_pending(&[r], &config);
        let population = exec
            .population
            .expect("the rule must state what it was handed");
        assert_eq!(
            (
                population.examined(),
                population.unreadable(),
                population.out_of_scope()
            ),
            (0, 0, 1),
            "{population:?}"
        );
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_header_none_type_is_out_of_scope_not_unreadable_for_field_untrimmed_value_observed_failing(
    ) {
        let r = record("code/src.rs", "code", "fn main() {}\n");
        let config = config_with_types(vec![(
            "code",
            crate::config::RecordTypeConfig {
                exclude_files: Vec::new(),
                required_fields: vec!["Reviewers".to_string()],
                ..type_config_with_shape(crate::header::HeaderShape::None)
            },
        )]);

        let (exec, findings) = field_untrimmed_value(&[r], &config);
        let population = exec
            .population
            .expect("the rule must state what it was handed");
        assert_eq!(
            (
                population.examined(),
                population.unreadable(),
                population.out_of_scope()
            ),
            (0, 0, 1),
            "{population:?}"
        );
        assert!(findings.is_empty(), "{findings:?}");
    }

    /// `MILE-140`: one rule, two fields, two severities.
    fn levelled(rule: &str, levels: &str) -> Config {
        crate::config::parse(&format!(
            "schema_version: 2\nrecord_types:\n  adr:\n    dir: docs/adr\n    required_fields: [Deciders, Reviewers]\nrules:\n  {rule}:\n    level: warn\n    field_levels: {levels}\n"
        ))
        .expect("config loads")
    }

    #[test]
    fn field_quality_reports_each_field_at_its_own_declared_level_observed_failing() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nDeciders:\nReviewers:\n---\n",
        );
        let config = levelled("field.quality", "{Deciders: error, Reviewers: warn}");
        let (_, findings) = field_quality(&[r], &config, &Default::default());
        let by = |f: &str| {
            findings
                .iter()
                .find(|x| x.message.contains(&format!("'{f}'")))
                .unwrap_or_else(|| panic!("no finding for {f}: {findings:?}"))
                .declared_severity
        };
        assert_eq!(by("Deciders"), Some(FindingSeverity::Error));
        assert_eq!(by("Reviewers"), Some(FindingSeverity::Warning));
    }

    #[test]
    fn an_unlisted_field_declares_no_severity_of_its_own_observed_failing() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nDeciders:\nReviewers:\n---\n",
        );
        let config = levelled("field.quality", "{Deciders: error}");
        let (_, findings) = field_quality(&[r], &config, &Default::default());
        let reviewers = findings
            .iter()
            .find(|x| x.message.contains("'Reviewers'"))
            .unwrap();
        assert_eq!(reviewers.declared_severity, None, "the rule level applies");
    }

    #[test]
    fn without_the_option_no_finding_declares_a_severity() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nDeciders:\nReviewers:\n---\n",
        );
        let config = config_for_required(vec![("adr", vec!["Deciders", "Reviewers"])]);
        let (_, findings) = field_quality(&[r], &config, &Default::default());
        assert_eq!(findings.len(), 2);
        assert!(findings.iter().all(|f| f.declared_severity.is_none()));
    }

    #[test]
    fn field_pending_reports_each_field_at_its_own_declared_level_observed_failing() {
        let r = record(
            "docs/adr/ADR-1-x.md",
            "adr",
            "---\nDeciders: Pending\nReviewers: Pending\n---\n",
        );
        let config = levelled("field.pending", "{Deciders: error}");
        let (_, findings) = field_pending(&[r], &config);
        let d = findings
            .iter()
            .find(|x| x.message.contains("'Deciders'"))
            .unwrap();
        let rv = findings
            .iter()
            .find(|x| x.message.contains("'Reviewers'"))
            .unwrap();
        assert_eq!(d.declared_severity, Some(FindingSeverity::Error));
        assert_eq!(rv.declared_severity, None);
    }
}
