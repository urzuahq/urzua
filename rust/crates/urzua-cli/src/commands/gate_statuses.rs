//! The refusal of a status gate on a type with no `statuses.values`, completed
//! with the values its records use (`MILE-442`, SPEC-3). The engine refuses the
//! configuration without opening a record; this reads them.

use std::path::{Path, PathBuf};

use urzua_core::config::{Config, RecordTypeConfig, RelationRole};
use yaml_serde::{Mapping, Value};

/// `message`, with the statuses in use when it is that refusal. Any other
/// message is returned as it is.
pub(crate) fn with_statuses_in_use(content: &str, message: String) -> String {
    match statuses_clause(content, &message) {
        Some(clause) => format!("{message}; {clause}"),
        None => message,
    }
}

fn statuses_clause(content: &str, message: &str) -> Option<String> {
    let mut value: Value = yaml_serde::from_str(content).ok()?;
    let gates = gated_statuses(&value);
    let (name, _) = gates
        .iter()
        .find(|(t, _)| message.contains(&urzua_core::authority::no_statuses_clause(t)))?;
    // With each gate's own statuses declared the rest of the file loads, so the
    // type's directories and field are read as `check` would read them.
    for (gated, to) in &gates {
        declare_if_absent(&mut value, gated, to);
    }
    let config: Config = urzua_core::config::parse(&yaml_serde::to_string(&value).ok()?).ok()?;
    let root = crate::discovery::find_repo_root(&[PathBuf::from(".")]).ok()?;
    Some(in_use(&root, config.record_types.get(name.as_str())?))
}

/// Each gate by status as its type and the statuses it names.
fn gated_statuses(config: &Value) -> Vec<(String, Value)> {
    config
        .get("authority")
        .and_then(|a| a.get("gates"))
        .and_then(Value::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(|g| Some((g.get("type")?.as_str()?.to_string(), g.get("to")?.clone())))
        .collect()
}

fn declare_if_absent(config: &mut Value, record_type: &str, to: &Value) {
    let statuses = config
        .get_mut("record_types")
        .and_then(|types| types.get_mut(record_type))
        .and_then(Value::as_mapping_mut)
        .map(|entry| {
            entry
                .entry(Value::from("statuses"))
                .or_insert_with(|| Value::Mapping(Mapping::new()))
        });
    let Some(values) = statuses.and_then(Value::as_mapping_mut).map(|s| {
        s.entry(Value::from("values"))
            .or_insert_with(|| Value::Sequence(Vec::new()))
    }) else {
        return;
    };
    let (Some(values), Some(to)) = (values.as_sequence_mut(), to.as_sequence()) else {
        return;
    };
    for status in to {
        if !values.contains(status) {
            values.push(status.clone());
        }
    }
}

fn in_use(root: &Path, record_type: &RecordTypeConfig) -> String {
    let dirs = record_type.all_dirs().collect::<Vec<_>>().join(", ");
    let field = record_type.relation_field(RelationRole::Status);
    let mut counts: Vec<(String, usize)> = Vec::new();
    let (mut read, mut without, mut unread) = (0usize, 0usize, 0usize);
    let mut files: Vec<PathBuf> = record_type
        .all_dirs()
        .flat_map(|dir| crate::discovery::files_in_record_dir(root, dir, true).unwrap_or_default())
        .filter(|rel| record_type.governs_path(rel))
        .collect();
    files.sort();
    files.dedup();
    for rel in files {
        let Ok(text) = urzua_io::read_to_string(&root.join(&rel)) else {
            unread += 1;
            continue;
        };
        let header = urzua_core::header::parse_with_shape(&text, record_type.header_shape);
        if header.parse_error.is_some() {
            unread += 1;
            continue;
        }
        read += 1;
        match urzua_core::authority::gate_status(&header, field) {
            None => without += 1,
            Some(status) => match counts.iter_mut().find(|(s, _)| s == status) {
                Some((_, n)) => *n += 1,
                None => counts.push((status.to_string(), 1)),
            },
        }
    }
    counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let mut parts: Vec<String> = counts.iter().map(|(s, n)| format!("'{s}' ({n})")).collect();
    if without > 0 && !counts.is_empty() {
        parts.push(format!("{without} with none"));
    }
    if unread > 0 {
        parts.push(format!("{unread} that could not be read"));
    }
    if read + unread == 0 {
        format!("no record in {dirs} states one yet, so the values are yours to choose")
    } else if counts.is_empty() {
        let unread = match unread {
            0 => String::new(),
            n => format!(", {n} that could not be read"),
        };
        format!("no record in {dirs} states a `{field}` ({read} read{unread})")
    } else {
        format!("the records in {dirs} use {}", parts.join(", "))
    }
}
