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
}

impl Schedule {
    /// How urgent a priority value is: smaller sorts first, `None` is a value
    /// that says nothing. A listed value ranks by its place in
    /// `priority_order`; with none declared a number ranks by its value.
    /// Anything else ranks after every one that does.
    pub fn priority_cmp(&self, a: Option<&str>, b: Option<&str>) -> Ordering {
        enum Rank {
            Listed(usize),
            Number(f64),
            Other,
            Missing,
        }
        let rank = |v: Option<&str>| match v.map(str::trim).filter(|v| !v.is_empty()) {
            None => Rank::Missing,
            Some(v) => match &self.priority_order {
                Some(order) => order
                    .iter()
                    .position(|o| o == v)
                    .map_or(Rank::Other, Rank::Listed),
                None => v
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .map_or(Rank::Other, Rank::Number),
            },
        };
        let tier = |r: &Rank| match r {
            Rank::Listed(_) | Rank::Number(_) => 0,
            Rank::Other => 1,
            Rank::Missing => 2,
        };
        let (ra, rb) = (rank(a), rank(b));
        tier(&ra).cmp(&tier(&rb)).then_with(|| match (&ra, &rb) {
            (Rank::Listed(x), Rank::Listed(y)) => x.cmp(y),
            (Rank::Number(x), Rank::Number(y)) => x.total_cmp(y),
            _ => Ordering::Equal,
        })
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
    if schedule.target.is_some() && !rt.status_decl().is_some_and(|d| has_terminal(&d)) {
        return Err(
            "`target` needs `statuses` declaring a `success` or `failure` status, so a record that is done can be told from one that is late".into(),
        );
    }
    Ok(())
}

fn has_terminal(decl: &crate::status_model::StatusDecl) -> bool {
    !decl.success.is_empty() || !decl.failure.is_empty()
}

impl RecordTypeConfig {
    /// The target-date field, when the type declares one.
    pub fn schedule_target(&self) -> Option<&str> {
        self.schedule.as_ref()?.target.as_deref()
    }
}
