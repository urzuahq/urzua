//! A record type's declared shape for an open-valued header field
//! (`MILE-381`): a pattern the value must match, a pattern it must not match,
//! and a maximum length, judged by `field.value-format`.
//!
//! ```yaml
//! record_types:
//!   skill:
//!     known_fields: [name, description]
//!     field_formats:
//!       name: {pattern: '^[a-z0-9]+(-[a-z0-9]+)*$', max_length: 64}
//!       description: {max_length: 1024, forbid_pattern: '<[A-Za-z/]'}
//! ```
//!
//! Each element of a comma-separated value (a YAML list reads as one) is
//! judged, as `field_values` judges them, unless the field declares
//! `whole_value: true`, which judges the value as one string so a limit on
//! prose that holds a comma applies to the prose. A pattern is unanchored: write `^`
//! and `$` to match the whole element. A length counts Unicode scalar values.

use crate::config::{ConfigError, RecordTypeConfig, RelationRole};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What one field declares: at least one of the three keys.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FieldFormat {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forbid_pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole_value: bool,
}

/// One declaration an element breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Breach<'a> {
    Pattern(&'a str),
    ForbidPattern(&'a str),
    MaxLength { limit: usize, length: usize },
}

impl FieldFormat {
    /// The units this format judges in `value`: its elements, or the whole
    /// value when `whole_value` is declared.
    pub fn units<'a>(&self, value: &'a str) -> Vec<&'a str> {
        if self.whole_value {
            vec![value.trim()]
        } else {
            crate::field_values::elements(value).collect()
        }
    }

    /// The declarations `element` breaks, in the order `pattern`,
    /// `forbid_pattern`, `max_length`.
    pub fn breaches(&self, element: &str) -> Vec<Breach<'_>> {
        let mut out = Vec::new();
        if let Some(p) = &self.pattern {
            if compiled(p).is_some_and(|re| !re.is_match(element)) {
                out.push(Breach::Pattern(p));
            }
        }
        if let Some(p) = &self.forbid_pattern {
            if compiled(p).is_some_and(|re| re.is_match(element)) {
                out.push(Breach::ForbidPattern(p));
            }
        }
        if let Some(limit) = self.max_length {
            let length = element.chars().count();
            if length > limit {
                out.push(Breach::MaxLength { limit, length });
            }
        }
        out
    }
}

/// Compiled once per process: the load already refused an invalid pattern.
fn compiled(pattern: &str) -> Option<Arc<regex::Regex>> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<regex::Regex>>>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
    cache
        .entry(pattern.to_string())
        .or_insert_with(|| regex::Regex::new(pattern).ok().map(Arc::new))
        .clone()
}

impl RecordTypeConfig {
    /// The shape `field` must have, when the type declares one.
    pub fn field_format(&self, field: &str) -> Option<&FieldFormat> {
        self.field_formats.as_ref().and_then(|m| m.get(field))
    }
}

/// `field_formats` as a type declares it: present with no value is refused.
pub(crate) fn deserialize<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<BTreeMap<String, FieldFormat>>, D::Error> {
    match Option::<BTreeMap<String, Option<FieldFormat>>>::deserialize(d)? {
        None => Err(serde::de::Error::custom(
            "`field_formats` is present with no value; give it a mapping or remove the key",
        )),
        Some(map) => map
            .into_iter()
            .map(|(field, f)| {
                f.map(|f| (field.clone(), f)).ok_or_else(|| {
                    serde::de::Error::custom(format!(
                        "`field_formats.{field}` is present with no value; declare `pattern`, `forbid_pattern` or `max_length`"
                    ))
                })
            })
            .collect::<Result<_, _>>()
            .map(Some),
    }
}

pub(crate) fn validate(types: &BTreeMap<String, RecordTypeConfig>) -> Result<(), ConfigError> {
    for (name, rt) in types {
        if let Some(map) = &rt.field_formats {
            validate_one(rt, map).map_err(|reason| ConfigError::InvalidDocumentModel {
                record_type: name.clone(),
                key: "field_formats",
                reason,
            })?;
        }
    }
    Ok(())
}

fn validate_one(rt: &RecordTypeConfig, map: &BTreeMap<String, FieldFormat>) -> Result<(), String> {
    if map.is_empty() {
        return Err(
            "is empty, which declares no format; name at least one field or remove the key".into(),
        );
    }
    let declared = rt.declared_fields();
    let status_field = rt.relation_field(RelationRole::Status);
    for (field, format) in map {
        if field == status_field {
            return Err(format!(
                "names '{field}', the status field, whose values are declared under `statuses.values`"
            ));
        }
        if !declared.contains(&crate::values::FieldName::new(field.as_str())) {
            return Err(format!(
                "names '{field}', which is in neither `required_fields` nor `known_fields`"
            ));
        }
        for (key, list) in [
            ("pointer_fields", &rt.pointer_fields),
            ("narrative_fields", &rt.narrative_fields),
        ] {
            if list.iter().flatten().any(|f| f == field) {
                return Err(format!(
                    "names '{field}', which is declared in `{key}` and holds references, not a free value"
                ));
            }
        }
        if format.pattern.is_none()
            && format.forbid_pattern.is_none()
            && format.max_length.is_none()
        {
            return Err(format!(
                "`{field}` declares nothing; declare `pattern`, `forbid_pattern` or `max_length`"
            ));
        }
        for (key, pattern) in [
            ("pattern", &format.pattern),
            ("forbid_pattern", &format.forbid_pattern),
        ] {
            let Some(p) = pattern else { continue };
            if p.is_empty() {
                return Err(format!("`{field}.{key}` is blank"));
            }
            regex::Regex::new(p).map_err(|e| {
                format!("`{field}.{key}` '{p}' is not a valid regular expression: {e}")
            })?;
        }
        if format.max_length == Some(0) {
            return Err(format!(
                "`{field}.max_length` is 0, which only a blank value could meet; give a positive length"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(extra: &str) -> Result<crate::config::Config, ConfigError> {
        crate::config::parse(&format!(
            "schema_version: 2\nrecord_types:\n  work:\n    dir: docs/work\n    required_fields: [Status]\n    known_fields: [name, Parent]\n    pointer_fields: [Parent]\n    narrative_fields: []\n{extra}"
        ))
    }

    fn err(extra: &str) -> String {
        load(extra).unwrap_err().to_string()
    }

    #[test]
    fn a_declared_format_loads() {
        let c = load("    field_formats: {name: {pattern: '^[a-z-]+$', forbid_pattern: '<', max_length: 64}}\n")
            .unwrap();
        let f = c.record_types["work"].field_format("name").unwrap();
        assert_eq!(f.pattern.as_deref(), Some("^[a-z-]+$"));
        assert_eq!(f.forbid_pattern.as_deref(), Some("<"));
        assert_eq!(f.max_length, Some(64));
    }

    #[test]
    fn bad_declarations_are_refused_at_load_naming_them() {
        let e = err("    field_formats: {name: {pattern: '['}}\n");
        assert!(
            e.contains("`name.pattern` '[' is not a valid regular expression")
                && e.contains("field_formats"),
            "{e}"
        );
        assert!(err("    field_formats: {name: {forbid_pattern: '(a'}}\n")
            .contains("`name.forbid_pattern` '(a' is not a valid"));
        let e = err("    field_formats: {Nope: {max_length: 3}}\n");
        assert!(
            e.contains("names 'Nope', which is in neither `required_fields` nor `known_fields`"),
            "{e}"
        );
        assert!(err("    field_formats: {Status: {max_length: 3}}\n").contains("status field"));
        assert!(err("    field_formats: {Parent: {max_length: 3}}\n").contains("pointer_fields"));
        assert!(err("    field_formats: {name: {}}\n").contains("declares nothing"));
        assert!(
            err("    field_formats: {name: {whole_value: true}}\n").contains("declares nothing")
        );
        assert!(err("    field_formats: {name: {whole_value: 1}}\n").contains("field_formats"));
        assert!(err("    field_formats: {name: {max_length: 0}}\n").contains("is 0"));
        assert!(err("    field_formats: {name: {pattern: ''}}\n").contains("is blank"));
        assert!(err("    field_formats: {name: {length: 3}}\n").contains("unknown field"));
        assert!(err("    field_formats: {name: {max_length: -1}}\n").contains("field_formats"));
        assert!(err("    field_formats: {}\n").contains("is empty"));
        assert!(err("    field_formats:\n").contains("present with no value"));
        assert!(err("    field_formats: {name: ~}\n").contains("`field_formats.name` is present"));
    }

    #[test]
    fn each_declaration_is_judged_on_its_own() {
        let f = FieldFormat {
            pattern: Some("^[a-z-]+$".into()),
            forbid_pattern: Some("<".into()),
            max_length: Some(4),
            ..Default::default()
        };
        assert!(f.breaches("ab-c").is_empty());
        assert_eq!(f.breaches("Ab"), [Breach::Pattern("^[a-z-]+$")]);
        assert_eq!(
            f.breaches("a<"),
            [Breach::Pattern("^[a-z-]+$"), Breach::ForbidPattern("<")]
        );
        assert_eq!(
            f.breaches("abcde"),
            [Breach::MaxLength {
                limit: 4,
                length: 5
            }]
        );
        let len = FieldFormat {
            max_length: Some(4),
            ..Default::default()
        };
        assert!(
            len.breaches("éééé").is_empty(),
            "a length counts characters, not bytes"
        );
    }
}
