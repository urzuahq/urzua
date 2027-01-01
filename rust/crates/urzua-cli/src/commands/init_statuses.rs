//! The statuses adopt mode reads from the records and proposes (`MILE-442`,
//! SPEC-5): the values as they are written, never which of them means accepted.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use urzua_core::config::RelationRole;
use urzua_core::field_state::classify_placeholders;
use urzua_core::header::{self, HeaderShape};
use urzua_core::FieldState;

use crate::commands::init::ProposedRecordType;

/// The statuses found in one proposed type's records.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ProposedStatuses {
    /// The field they were read from, as the records spell it.
    pub field: String,
    /// What is written to `statuses.values`, in the order first read.
    pub values: Vec<String>,
    /// Statuses that differ from a proposed value only in letter case, spacing
    /// or punctuation, and so are not proposed beside it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_spellings: Vec<OtherSpelling>,
    /// Statuses that carry more than a state (a number, a link, a list).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_proposed: Vec<StatusInFiles>,
    /// The records that state no status.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub records_without: Vec<String>,
    /// The records whose status is not known, because the file or its header
    /// could not be read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub records_unread: Vec<UnreadRecord>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct UnreadRecord {
    pub file: String,
    pub why: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct OtherSpelling {
    pub value: String,
    pub written_as: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct StatusInFiles {
    pub value: String,
    pub files: Vec<String>,
}

fn status_field() -> &'static str {
    RelationRole::Status.default_field_name()
}

impl ProposedStatuses {
    /// Whether `status.undeclared-value` would read a record: the rules match
    /// the field's name exactly, and a type with no value has nothing to judge.
    pub(crate) fn is_examined(&self) -> bool {
        !self.values.is_empty() && self.field == status_field()
    }

    fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if !self.values.is_empty() {
            notes.push(format!(
                "`statuses.values` lists the statuses the records state; which of them mean accepted is yours to declare, under `statuses.success` (and `statuses.failure` for a refusal), and until then none does: {}",
                self.values.join(", ")
            ));
        }
        if !self.values.is_empty() && !self.is_examined() {
            notes.push(format!(
                "the records write the field as `{0}` and the rules read `{1}`, so `status.undeclared-value` is not proposed: declare `relation_fields: {{status: {0}}}` on this type, then enable it",
                self.field,
                status_field()
            ));
        }
        for other in &self.other_spellings {
            notes.push(format!(
                "`{}` is read as another spelling of `{}`, which more records use, and is not listed: {}",
                other.written_as,
                other.value,
                other.files.join(", ")
            ));
        }
        for other in &self.not_proposed {
            notes.push(format!(
                "`{}` says more than a state, so it is not listed: {}",
                other.value,
                other.files.join(", ")
            ));
        }
        if !self.records_without.is_empty() {
            notes.push(format!(
                "{} record(s) state no status: {}",
                self.records_without.len(),
                self.records_without.join(", ")
            ));
        }
        if !self.records_unread.is_empty() {
            let unread: Vec<String> = self
                .records_unread
                .iter()
                .map(|u| format!("{} ({})", u.file, u.why))
                .collect();
            notes.push(format!(
                "{} record(s) could not be read, so whether they state a status is not known: {}",
                unread.len(),
                unread.join(", ")
            ));
        }
        notes
    }
}

/// Reads the status of every record of each proposed type with a header, and
/// notes what it found on the type. Reads only.
pub(crate) fn propose(
    repo_root: &Path,
    discovered: &[PathBuf],
    proposed: &mut [ProposedRecordType],
) {
    for rt in proposed {
        if rt.header_shape == HeaderShape::None {
            continue;
        }
        let mut files: Vec<&PathBuf> = discovered
            .iter()
            .filter(|rel| rel.parent() == Some(Path::new(&rt.dir)))
            .filter(|rel| {
                rel.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    urzua_core::record::is_governed_record_filename(n)
                        && !rt.exclude_files.iter().any(|x| x == n)
                })
            })
            .collect();
        files.sort();
        let found = read(repo_root, &files);
        rt.notes.extend(found.notes());
        rt.statuses = Some(found);
    }
}

/// The key two spellings of one status share.
fn spelling_key(value: &str) -> String {
    let key: String = value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    if key.is_empty() {
        value.to_string()
    } else {
        key
    }
}

/// Whether a status is a state on its own, and not one with a record, a date, a
/// link or a choice beside it.
fn is_a_state(value: &str) -> bool {
    !value
        .chars()
        .any(|c| c.is_ascii_digit() || matches!(c, '|' | '[' | ']' | '\n'))
}

/// One spelling of a status and the files that write it.
type Spelling = (String, Vec<String>);

fn read(repo_root: &Path, files: &[&PathBuf]) -> ProposedStatuses {
    let mut fields: BTreeMap<String, usize> = BTreeMap::new();
    let mut groups: Vec<(String, Vec<Spelling>)> = Vec::new();
    let mut not_proposed: Vec<StatusInFiles> = Vec::new();
    let mut records_without = Vec::new();
    let mut records_unread = Vec::new();
    for rel in files {
        let shown = rel.to_string_lossy().to_string();
        let (field, value) = match status_of(&repo_root.join(rel)) {
            Ok(Some(found)) => found,
            Ok(None) => {
                records_without.push(shown);
                continue;
            }
            Err(why) => {
                records_unread.push(UnreadRecord { file: shown, why });
                continue;
            }
        };
        *fields.entry(field).or_default() += 1;
        if !is_a_state(&value) {
            match not_proposed.iter_mut().find(|s| s.value == value) {
                Some(s) => s.files.push(shown),
                None => not_proposed.push(StatusInFiles {
                    value,
                    files: vec![shown],
                }),
            }
            continue;
        }
        let key = spelling_key(&value);
        let at = groups
            .iter()
            .position(|(k, _)| *k == key)
            .unwrap_or_else(|| {
                groups.push((key, Vec::new()));
                groups.len() - 1
            });
        let spellings = &mut groups[at].1;
        match spellings.iter_mut().find(|(s, _)| *s == value) {
            Some((_, files)) => files.push(shown),
            None => spellings.push((value, vec![shown])),
        }
    }
    let mut values = Vec::new();
    let mut other_spellings = Vec::new();
    for (_, mut spellings) in groups {
        let most = spellings.iter().map(|(_, f)| f.len()).max().unwrap_or(0);
        let at = spellings.iter().position(|(_, f)| f.len() == most);
        let (value, _) = spellings.remove(at.unwrap_or(0));
        other_spellings.extend(
            spellings
                .into_iter()
                .map(|(written_as, files)| OtherSpelling {
                    value: value.clone(),
                    written_as,
                    files,
                }),
        );
        values.push(value);
    }
    // The name the rules read wins where any record uses it; otherwise the one
    // most records write.
    let field = if fields.is_empty() || fields.contains_key(status_field()) {
        status_field().to_string()
    } else {
        let most = fields.values().max().copied().unwrap_or(0);
        fields
            .into_iter()
            .find(|(_, n)| *n == most)
            .map(|(name, _)| name)
            .unwrap_or_default()
    };
    ProposedStatuses {
        field,
        values,
        other_spellings,
        not_proposed,
        records_without,
        records_unread,
    }
}

/// The status a record states and the field it is in, in any letter case;
/// `None` when it has none, or a blank or placeholder one. An `Err` is a file or
/// a header that could not be read, and says nothing about the status.
fn status_of(path: &Path) -> Result<Option<(String, String)>, String> {
    let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let header = header::parse_with_shape(&content, HeaderShape::YamlFrontmatter);
    if let Some(why) = header.parse_error {
        return Err(why);
    }
    let Some(value) = urzua_core::authority::gate_status(&header, status_field()) else {
        return Ok(None);
    };
    // `Pending` is a marker elsewhere and a status here.
    if classify_placeholders(Some(value), None) == FieldState::Placeholder {
        return Ok(None);
    }
    let field = if header.get(status_field()).is_some() {
        status_field()
    } else {
        header
            .fields
            .iter()
            .map(|f| f.key.as_str())
            .find(|k| k.eq_ignore_ascii_case(status_field()))
            .unwrap_or(status_field())
    };
    Ok(Some((field.to_string(), value.to_string())))
}
