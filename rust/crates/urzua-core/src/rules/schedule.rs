use super::*;

/// `schedule.past-target` (`MILE-410`): a record whose declared target date is
/// before today (`--as-of`, UTC) while its status is not one its type declares
/// `success` or `failure`. The population is the records of types that declare
/// `schedule.target`; a type that does not is not examined. A missing, blank,
/// placeholder or pending target is eligible and unexamined, and a value that
/// is not a real `YYYY-MM-DD` date is a finding, never a skip.
pub fn schedule_past_target(
    records: &[Record],
    config: &Config,
    now_unix: i64,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_SCHEDULE_PAST_TARGET;
    let targets_by_type: HashMap<String, Vec<String>> = config
        .record_types
        .iter()
        .filter_map(|(name, t)| {
            t.schedule_target()
                .map(|f| (name.clone(), vec![f.to_string()]))
        })
        .collect();
    let statuses = statuses_by_type(config);
    let today = now_unix.div_euclid(86_400) * 86_400;
    let mut findings = Vec::new();
    let slots = field_slots(records, &targets_by_type);
    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |(record, _)| *record,
        |(record, field)| {
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            let decl = statuses.get(&record.record_type);
            let value = record.header.get(field.as_str());
            let Some(value) = value.filter(|_| classify_with(value, decl) == FieldState::Present)
            else {
                return Outcome::Absent;
            };
            let value = value.trim();
            let target = match date_unix(value) {
                Ok(t) => t,
                Err(problem) => {
                    findings.push(Finding::new(
                        RULE_ID,
                        FindingSeverity::Warning,
                        record.path.clone(),
                        ActionSource::new("target-invalid").field(field.as_str()),
                        format!("{field} '{value}' {problem}, so it cannot be compared with today"),
                    ));
                    return Outcome::Examined;
                }
            };
            let status_field = relation_field_name(
                config,
                &record.record_type,
                crate::config::RelationRole::Status,
            );
            let status = record.header.get(status_field).map(str::trim);
            let finished = status.is_some_and(|s| decl.is_some_and(|d| d.is_terminal(s)));
            if target < today && !finished {
                findings.push(Finding::new(
                    RULE_ID,
                    FindingSeverity::Warning,
                    record.path.clone(),
                    ActionSource::new("past-target").field(field.as_str()),
                    format!(
                        "{field} {value} has passed and {status_field} is {}, not a status that finishes a {}",
                        status.map_or("not stated".to_string(), |s| format!("'{s}'")),
                        record.record_type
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

/// `schedule.priority-missing`: a record whose status a type lists under
/// `schedule.require_priority` and whose priority field states no real value.
/// The population is one slot per record of a type that declares the key;
/// a record at another status is eligible and unexamined.
pub fn schedule_priority_missing(
    records: &[Record],
    config: &Config,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_SCHEDULE_PRIORITY_MISSING;
    let fields_by_type: HashMap<String, Vec<String>> = config
        .record_types
        .iter()
        .filter_map(|(name, t)| {
            t.schedule_require_priority()
                .map(|(field, _)| (name.clone(), vec![field.to_string()]))
        })
        .collect();
    let statuses = statuses_by_type(config);
    let mut findings = Vec::new();
    let slots = field_slots(records, &fields_by_type);
    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Field,
        slots,
        |(record, _)| *record,
        |(record, field)| {
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            let Some((_, listed)) = config
                .record_types
                .get(&record.record_type)
                .and_then(|t| t.schedule_require_priority())
            else {
                return Outcome::Absent;
            };
            let status_field = relation_field_name(
                config,
                &record.record_type,
                crate::config::RelationRole::Status,
            );
            let status = record.header.get(status_field).map(str::trim);
            let Some(status) = status.filter(|s| listed.iter().any(|l| l == s)) else {
                return Outcome::Absent;
            };
            let value = record.header.get(field.as_str());
            let (variant, state) = match classify_with(value, statuses.get(&record.record_type)) {
                FieldState::Present => return Outcome::Examined,
                FieldState::Blank if value.is_none() => ("priority-missing", "missing"),
                FieldState::Blank => ("priority-missing", "blank"),
                FieldState::Placeholder => ("priority-placeholder", "a placeholder"),
                FieldState::Pending => ("priority-pending", "pending"),
            };
            findings.push(Finding::new(
                RULE_ID,
                FindingSeverity::Warning,
                record.path.clone(),
                ActionSource::new(variant).field(field.as_str()),
                format!(
                    "{field} is {state} while {status_field} is '{status}', a status its {} type requires one at",
                    record.record_type
                ),
            ));
            Outcome::Examined
        },
    );
    (
        RuleExecution::ran(RULE_ID, population, examined_records),
        findings,
    )
}

/// `schedule.priority-cap`: more records of a type that are not done than
/// `schedule.max_in` allows for one priority value, one finding per type and
/// value. The population is one slot per record of a type that declares the
/// key; a record that is done or holds an uncapped value is eligible and
/// unexamined.
pub fn schedule_priority_cap(records: &[Record], config: &Config) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_SCHEDULE_PRIORITY_CAP;
    let candidates: Vec<&Record> = records
        .iter()
        .filter(|r| {
            config
                .record_types
                .get(&r.record_type)
                .is_some_and(|t| t.schedule_max_in().is_some())
        })
        .collect();
    let statuses = statuses_by_type(config);
    let mut holders: std::collections::BTreeMap<(String, String), Vec<&Record>> =
        std::collections::BTreeMap::new();
    let (population, examined_records) = scoped_census_records(
        config,
        PopulationUnit::Record,
        candidates,
        |record| *record,
        |record| {
            if record.header.is_unreadable() {
                return Outcome::Unreadable;
            }
            let Some((field, caps)) = config
                .record_types
                .get(&record.record_type)
                .and_then(|t| t.schedule_max_in())
            else {
                return Outcome::Absent;
            };
            let decl = statuses.get(&record.record_type);
            let status_field = relation_field_name(
                config,
                &record.record_type,
                crate::config::RelationRole::Status,
            );
            let finished = record
                .header
                .get(status_field)
                .map(str::trim)
                .is_some_and(|s| decl.is_some_and(|d| d.is_terminal(s)));
            let value = record.header.get(field);
            if finished || classify_with(value, decl) != FieldState::Present {
                return Outcome::Absent;
            }
            let value = value.map_or("", str::trim);
            if !caps.contains_key(value) {
                return Outcome::Absent;
            }
            holders
                .entry((record.record_type.clone(), value.to_string()))
                .or_default()
                .push(record);
            Outcome::Examined
        },
    );
    let mut findings = Vec::new();
    for ((record_type, value), mut held) in holders {
        let Some((field, caps)) = config
            .record_types
            .get(&record_type)
            .and_then(|t| t.schedule_max_in())
        else {
            continue;
        };
        let cap = caps.get(&value).copied().unwrap_or(i64::MAX);
        if (held.len() as i64) <= cap {
            continue;
        }
        held.sort_by(|a, b| a.path.cmp(&b.path));
        let names: Vec<String> = held
            .iter()
            .map(|r| {
                r.identity_stem().map_or_else(
                    || r.path.display().to_string(),
                    |stem| crate::values::RecordId::new(stem).to_string(),
                )
            })
            .collect();
        findings.push(Finding::new(
            RULE_ID,
            FindingSeverity::Warning,
            held[0].path.clone(),
            ActionSource::new("priority-cap").field(field),
            format!(
                "{} {record_type} records that are not done hold {field} {value}, over the cap of {cap}: {}",
                held.len(),
                names.join(", ")
            ),
        ));
    }
    (
        RuleExecution::ran(RULE_ID, population, examined_records),
        findings,
    )
}
