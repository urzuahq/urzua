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
