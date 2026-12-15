//! A record type's declared schedule fields (`MILE-410`): the header fields
//! that hold a target date, an estimate and a priority, and the order a
//! priority's values run in. The engine names none of the fields; a repository
//! declares them, `urzua roadmap` orders by them and `schedule.past-target`
//! reads the target.
//!
//! ```yaml
//! record_types:
//!   milestone:
//!     known_fields: [Target, Estimate, Priority]
//!     schedule:
//!       target: Target
//!       estimate: Estimate
//!       priority: Priority
//!       priority_order: [P0, P1, P2]
//! ```
//!
//! Every key is optional. `priority_order` lists the values from most to least
//! urgent; a value it does not list sorts after those it does. With no
//! `priority_order` a numeric priority sorts ascending.
//!
//! `require_priority` (statuses that must state a priority) and `max_in` (a cap
//! per priority value on records not done) are opt-in: with neither,
//! `schedule.priority-missing` and `schedule.priority-cap` examine nothing.

use crate::config::{ConfigError, RecordTypeConfig, RelationRole};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority_order: Option<Vec<String>>,
    /// Statuses at which a record must state a real priority
    /// (`schedule.priority-missing`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_priority: Option<Vec<String>>,
    /// The most records of the type that are not done a priority value may
    /// hold (`schedule.priority-cap`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_in: Option<BTreeMap<String, i64>>,
}

/// Where one record's priority sorts. Each record's key comes from its own
/// type's declaration, so comparing two keys is a total order even when the
/// records' types declare different `priority_order` lists.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriorityKey {
    tier: u8,
    rank: f64,
}

impl PriorityKey {
    /// A record whose type declares no priority, or states no value: last.
    pub const MISSING: PriorityKey = PriorityKey { tier: 2, rank: 0.0 };

    pub fn order(&self, other: &Self) -> Ordering {
        self.tier
            .cmp(&other.tier)
            .then_with(|| self.rank.total_cmp(&other.rank))
    }
}

impl Schedule {
    /// How urgent a priority value is. A value `priority_order` lists ranks by
    /// its place; with no `priority_order` a number ranks by its value. Any
    /// other value ranks after those, and no value ranks last.
    pub fn priority_key(&self, value: Option<&str>) -> PriorityKey {
        let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else {
            return PriorityKey::MISSING;
        };
        let rank = match &self.priority_order {
            Some(order) => order.iter().position(|o| o == v).map(|i| i as f64),
            None => v.parse::<f64>().ok().filter(|n| n.is_finite()),
        };
        match rank {
            Some(rank) => PriorityKey { tier: 0, rank },
            None => PriorityKey { tier: 1, rank: 0.0 },
        }
    }
}

/// `schedule` as a type declares it: present with no value is refused.
pub(crate) fn deserialize<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Schedule>, D::Error> {
    match Option::<Schedule>::deserialize(d)? {
        None => Err(serde::de::Error::custom(
            "`schedule` is present with no value; give it a mapping or remove the key",
        )),
        some => Ok(some),
    }
}

pub(crate) fn validate(types: &BTreeMap<String, RecordTypeConfig>) -> Result<(), ConfigError> {
    for (name, rt) in types {
        if let Some(schedule) = &rt.schedule {
            validate_one(rt, schedule).map_err(|reason| ConfigError::InvalidDocumentModel {
                record_type: name.clone(),
                key: "schedule",
                reason,
            })?;
        }
    }
    Ok(())
}

fn validate_one(rt: &RecordTypeConfig, schedule: &Schedule) -> Result<(), String> {
    if *schedule == Schedule::default() {
        return Err(
            "declares nothing; declare `target`, `estimate`, `priority` or `priority_order`".into(),
        );
    }
    let declared = rt.declared_fields();
    let status_field = rt.relation_field(RelationRole::Status);
    let named = [
        ("target", &schedule.target),
        ("estimate", &schedule.estimate),
        ("priority", &schedule.priority),
    ];
    for (key, field) in named {
        let Some(field) = field else { continue };
        if field.trim().is_empty() {
            return Err(format!("`{key}` is blank"));
        }
        if field == status_field {
            return Err(format!("`{key}` names '{field}', the status field"));
        }
        if !declared.contains(&crate::values::FieldName::new(field.as_str())) {
            return Err(format!(
                "`{key}` names '{field}', which is in neither `required_fields` nor `known_fields`"
            ));
        }
        for (list_key, list) in [
            ("pointer_fields", &rt.pointer_fields),
            ("narrative_fields", &rt.narrative_fields),
        ] {
            if list.iter().flatten().any(|f| f == field) {
                return Err(format!(
                    "`{key}` names '{field}', which is declared in `{list_key}` and holds references"
                ));
            }
        }
        if named
            .iter()
            .any(|(other, f)| *other != key && f.as_ref() == Some(field))
        {
            return Err(format!(
                "`{key}` names '{field}', which another key names too"
            ));
        }
    }
    if let Some(order) = &schedule.priority_order {
        if schedule.priority.is_none() {
            return Err("`priority_order` needs `priority`, the field it orders".into());
        }
        if order.is_empty() {
            return Err("`priority_order` is empty; list the values or remove the key".into());
        }
        for (i, value) in order.iter().enumerate() {
            if value.trim().is_empty() {
                return Err("`priority_order` holds a blank value".into());
            }
            if order[..i].contains(value) {
                return Err(format!("`priority_order` lists '{value}' twice"));
            }
        }
    }
    validate_priority_rules(rt, schedule)?;
    if schedule.target.is_some() && !rt.status_decl().is_some_and(|d| has_terminal(&d)) {
        return Err(
            "`target` needs `statuses` declaring a `success` or `failure` status, so a record that is done can be told from one that is late".into(),
        );
    }
    Ok(())
}

fn validate_priority_rules(rt: &RecordTypeConfig, schedule: &Schedule) -> Result<(), String> {
    if let Some(statuses) = &schedule.require_priority {
        if schedule.priority.is_none() {
            return Err("`require_priority` needs `priority`, the field it requires".into());
        }
        if statuses.is_empty() {
            return Err("`require_priority` is empty; list the statuses or remove the key".into());
        }
        let declared = rt.status_decl().map(|d| d.values).unwrap_or_default();
        for status in statuses {
            if !declared.contains(status) {
                return Err(format!(
                    "`require_priority` lists '{status}', which is not in the type's `statuses.values`"
                ));
            }
        }
    }
    if let Some(caps) = &schedule.max_in {
        if schedule.priority.is_none() {
            return Err("`max_in` needs `priority`, the field it counts".into());
        }
        if !rt.status_decl().is_some_and(|d| has_terminal(&d)) {
            return Err(
                "`max_in` needs `statuses` declaring a `success` or `failure` status, so a record that is done can be told from one that is not".into(),
            );
        }
        let Some(order) = &schedule.priority_order else {
            return Err(
                "`max_in` needs `priority_order`, which lists the values it may cap".into(),
            );
        };
        if caps.is_empty() {
            return Err("`max_in` is empty; cap a value or remove the key".into());
        }
        for (value, cap) in caps {
            if !order.contains(value) {
                return Err(format!(
                    "`max_in` names '{value}', which is not in `priority_order`"
                ));
            }
            if *cap < 1 {
                return Err(format!(
                    "`max_in` caps '{value}' at {cap}; a cap is a positive number"
                ));
            }
        }
    }
    Ok(())
}

fn has_terminal(decl: &crate::status_model::StatusDecl) -> bool {
    !decl.success.is_empty() || !decl.failure.is_empty()
}

impl RecordTypeConfig {
    /// The priority field and the statuses that must state it, when the type
    /// declares `require_priority`.
    pub fn schedule_require_priority(&self) -> Option<(&str, &[String])> {
        let s = self.schedule.as_ref()?;
        Some((s.priority.as_deref()?, s.require_priority.as_deref()?))
    }

    /// The priority field and the cap per priority value, when the type
    /// declares `max_in`.
    pub fn schedule_max_in(&self) -> Option<(&str, &BTreeMap<String, i64>)> {
        let s = self.schedule.as_ref()?;
        Some((s.priority.as_deref()?, s.max_in.as_ref()?))
    }

    /// The target-date field, when the type declares one.
    pub fn schedule_target(&self) -> Option<&str> {
        self.schedule.as_ref()?.target.as_deref()
    }
}
