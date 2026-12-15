//! `status.decider-group-needed` (`ADR-109`, `MILE-391`): every status move an
//! `authority` status gate names, with the decider group it needs and the
//! logins a committed table resolves for that group. Who approved is judged
//! elsewhere; this rule only says who must.

use super::*;
use crate::authority::BaseAuthority;
use crate::config::RelationRole;
use crate::report::{census_paths, Outcome};

/// The committed table and the commit it was read from. `None` on a run with
/// no committed revision to read (a sweep), and where that revision declares
/// no `authority` or could not be read: the change's own table never names
/// the group.
pub struct CommittedAuthority<'a> {
    pub table: &'a BaseAuthority,
    pub rev: Option<&'a str>,
    /// The `record_types` of the config at `rev`. A record's type and status
    /// field are read from it, so the change's own config cannot rename a type
    /// out of its gate; `None` when it did not load, and the head's are used.
    pub record_types:
        Option<&'a std::collections::BTreeMap<String, crate::config::RecordTypeConfig>>,
}

pub fn decider_group_needed(
    changed: Option<&[PathBuf]>,
    records: &[Record],
    config: &Config,
    committed: Option<&HashMap<PathBuf, CommittedStatus>>,
    authority: CommittedAuthority<'_>,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_STATUS_DECIDER_GROUP_NEEDED;
    let (Some(changed), Some(table), Some(rev)) =
        (changed, authority.table.declared(), authority.rev)
    else {
        return not_applicable(RULE_ID);
    };
    let mut paths: Vec<&PathBuf> = changed.iter().collect();
    paths.sort();
    paths.dedup();
    let mut findings = Vec::new();
    let mut looked: HashSet<&Path> = HashSet::new();
    for path in &paths {
        let Some(record) = records.iter().find(|r| &r.path == *path) else {
            continue;
        };
        let (record_type, field) = match authority.record_types {
            Some(types) => {
                let Some((name, rt)) = types.iter().find(|(_, rt)| rt.governs_path(&record.path))
                else {
                    continue;
                };
                (name.as_str(), rt.relation_field(RelationRole::Status))
            }
            None => (
                record.record_type.as_str(),
                relation_field_name(config, &record.record_type, RelationRole::Status),
            ),
        };
        let Some(to) = crate::authority::gate_status(&record.header, field) else {
            continue;
        };
        looked.insert(record.path.as_path());
        let from = match committed.and_then(|c| c.get(&record.path)) {
            Some(CommittedStatus::Status(old)) if crate::authority::same_status(old, to) => {
                continue
            }
            Some(CommittedStatus::Status(old)) => Some(old.as_str()),
            _ => None,
        };
        for gate in table.status_gates(record_type, to) {
            let logins = table
                .deciders
                .get(&gate.by)
                .map(|g| g.logins.clone())
                .unwrap_or_default();
            let moved = match from {
                Some(old) => format!("{field} moved from '{old}' to '{to}'"),
                None => format!("{field} is '{to}' and has no committed value to move from"),
            };
            let mut finding = Finding::new(
                RULE_ID,
                FindingSeverity::Info,
                record.path.clone(),
                ActionSource::new("gated-move-needs-group"),
                format!(
                    "{}: {moved} (gate: {}); it needs a login in the decider group '{}' ({})",
                    record.path.display(),
                    gate.describe(),
                    gate.by,
                    logins.join(", "),
                ),
            )
            .with_detail(
                "record",
                record_id(record).unwrap_or_else(|| record.path.display().to_string()),
            )
            .with_detail("field", field)
            .with_detail("to", to)
            .with_detail("gate", gate.describe())
            .with_detail("group", gate.by.clone())
            .with_detail_list("logins", logins)
            .with_detail("authority_rev", rev);
            if let Some(old) = from {
                finding = finding.with_detail("from", old);
            }
            findings.push(finding);
        }
    }
    let (population, examined) = census_paths(paths, |path| {
        if looked.contains(path.as_path()) {
            Outcome::Examined
        } else {
            Outcome::Absent
        }
    });
    (
        RuleExecution::ran(RULE_ID, population, examined.clone()).with_examined_paths(examined),
        findings,
    )
}
