//! `revision-log.row-removed` (`MILE-313`): every revision-log row a changed
//! record had at the merge base is still in its log.

use super::revision_log::{log_marker_line, parse_log_table, split_cells};
use super::*;
use crate::config::{strip_emphasis, RevisionLogId, RevisionLogShape};
use crate::report::{census_records, Outcome};

/// What the caller read of the merge base for each changed record it held.
#[derive(Debug, Clone, Default)]
pub struct BaseLogs {
    /// Each record's merge-base copy, by its path now.
    pub texts: HashMap<PathBuf, String>,
    /// How each record's log was declared at the merge base; the head's
    /// declaration where there is none.
    pub ids: HashMap<PathBuf, RevisionLogId>,
    /// The records whose merge-base copy exists and could not be read.
    pub unreadable: HashSet<PathBuf>,
    /// Each record renamed since the merge base: its path there, and now.
    pub renamed: Vec<(PathBuf, PathBuf)>,
}

struct Row {
    cells: Vec<String>,
    key: String,
}

struct Table {
    header: Vec<String>,
    rows: Vec<Row>,
    /// The 1-based line that opens the log.
    line: usize,
}

/// A cell as it reads: a backslash escape is the character it escapes, runs of
/// whitespace are one space, and emphasis around the whole cell is dropped.
fn plain(cell: &str) -> String {
    let mut text = String::with_capacity(cell.len());
    let mut chars = cell.chars().peekable();
    while let Some(c) = chars.next() {
        let escapes = c == '\\' && chars.peek().is_some_and(char::is_ascii_punctuation);
        text.push(if escapes {
            chars.next().unwrap_or(c)
        } else {
            c
        });
    }
    let text = strip_emphasis(&text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cells as one comparable text. A pipe inside a cell and one between cells
/// read the same, so escaping a stray pipe does not change the row.
fn key_of<'a>(cells: impl Iterator<Item = &'a str>) -> String {
    let joined = cells.collect::<Vec<_>>().join("|");
    joined
        .split('|')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("|")
}

/// The log `id` opens in `text`, read by its cells alone: no column has to be
/// found for a row to be there.
fn table(text: &str, id: &RevisionLogId) -> Option<Table> {
    let lines: Vec<&str> = text.lines().collect();
    let marker = log_marker_line(&lines, id)?;
    let log = parse_log_table(&lines, marker, &RevisionLogShape::default()).ok()?;
    let cells = |line: usize| -> Vec<String> {
        split_cells(lines[line - 1].trim_start().trim_start_matches('>'))
            .into_iter()
            .map(plain)
            .collect()
    };
    Some(Table {
        header: log.first_table_line.map(cells).unwrap_or_default(),
        rows: log
            .entries
            .iter()
            .map(|e| {
                let cells = cells(e.line);
                let key = key_of(cells.iter().map(String::as_str));
                Row { cells, key }
            })
            .filter(|r| r.cells.iter().any(|c| !c.is_empty()))
            .collect(),
        line: marker + 1,
    })
}

/// Which base column each head column is, as `(base, head)` indexes: by name,
/// then the columns left over in order when each side has as many, so a renamed
/// column is still compared. Without one shared column, by position.
fn paired_columns(base: &[String], head: &[String]) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let mut head_left: Vec<usize> = (0..head.len()).collect();
    let mut base_left = Vec::new();
    for (i, name) in base.iter().enumerate() {
        match head_left.iter().position(|&j| head[j] == *name) {
            Some(at) => pairs.push((i, head_left.remove(at))),
            None => base_left.push(i),
        }
    }
    if base_left.len() == head_left.len() {
        pairs.extend(base_left.into_iter().zip(head_left));
    }
    if pairs.is_empty() {
        pairs = (0..base.len().min(head.len())).map(|i| (i, i)).collect();
    }
    pairs.sort_unstable();
    pairs
}

/// The text a link to `old` has that one to `new` has not, with what replaces
/// it: from the last component that differs to the end, without the extension.
fn renamed_text(old: &Path, new: &Path) -> Option<(String, String)> {
    let parts = |p: &Path| -> Vec<String> {
        p.with_extension("")
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    let (old, new) = (parts(old), parts(new));
    let same = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let tail = |p: &[String]| {
        p.len()
            .checked_sub(same + 1)
            .map(|from| p[from..].join("/"))
    };
    Some((tail(&old)?, tail(&new)?))
}

/// How the rows of two tables are compared.
struct Comparison<'a> {
    base: &'a Table,
    head: &'a Table,
    columns: Vec<(usize, usize)>,
    /// The tables have the same columns in the same places, so a whole row is
    /// compared, cells beyond the header included.
    whole: bool,
    renamed: &'a [(String, String)],
    classes: &'a [String],
    /// The head column that holds the class.
    class_at: Option<usize>,
}

impl Comparison<'_> {
    fn base_key(&self, row: &Row, skip: Option<usize>) -> String {
        if self.whole && skip.is_none() {
            return row.key.clone();
        }
        self.key(row, skip, |pair| pair.0)
    }

    fn head_key(&self, row: &Row, skip: Option<usize>) -> String {
        if self.whole && skip.is_none() {
            return row.key.clone();
        }
        self.key(row, skip, |pair| pair.1)
    }

    fn key(&self, row: &Row, skip: Option<usize>, side: fn(&(usize, usize)) -> usize) -> String {
        key_of(
            self.columns
                .iter()
                .filter(|(_, h)| Some(*h) != skip)
                .map(|pair| row.cells.get(side(pair)).map_or("", String::as_str)),
        )
    }

    /// Whether `now` is `then` with links to a renamed record brought up to
    /// date, or with a class the configuration accepts in place of one it does
    /// not: both are edits another rule asks for.
    fn repaired(&self, then: &Row, now: &Row) -> bool {
        let relinked = |text: String| {
            self.renamed
                .iter()
                .fold(text, |t, (old, new)| t.replace(old, new))
        };
        if relinked(self.base_key(then, None)) == self.head_key(now, None) {
            return true;
        }
        let Some(class_at) = self.class_at else {
            return false;
        };
        let Some((class_then, _)) = self.columns.iter().find(|(_, h)| *h == class_at) else {
            return false;
        };
        let accepted =
            |row: &Row, at: usize| row.cells.get(at).is_some_and(|c| self.classes.contains(c));
        then.cells.len() <= self.base.header.len()
            && now.cells.len() == self.head.header.len()
            && !accepted(then, *class_then)
            && accepted(now, class_at)
            && relinked(self.base_key(then, self.class_at)) == self.head_key(now, self.class_at)
    }

    /// The base rows the head has fewer copies of, in the base's order, each
    /// with whether a copy is left.
    fn removed(&self) -> Vec<(&Row, bool)> {
        let mut free: Vec<&Row> = self.head.rows.iter().collect();
        let mut missing = Vec::new();
        for row in &self.base.rows {
            let key = self.base_key(row, None);
            match free.iter().position(|r| self.head_key(r, None) == key) {
                Some(i) => drop(free.remove(i)),
                None => missing.push((row, key)),
            }
        }
        missing.retain(
            |(row, _)| match free.iter().position(|r| self.repaired(row, r)) {
                Some(i) => {
                    free.remove(i);
                    false
                }
                None => true,
            },
        );
        missing
            .into_iter()
            .map(|(row, key)| {
                let left = self.head.rows.iter().any(|r| self.head_key(r, None) == key);
                (row, left)
            })
            .collect()
    }
}

/// The row by its columns, each cell cut to what fits in a message.
fn named(header: &[String], row: &Row) -> String {
    const SHOWN: usize = 120;
    row.cells
        .iter()
        .enumerate()
        .map(|(i, cell)| {
            let mut text: String = cell.chars().take(SHOWN).collect();
            if cell.chars().count() > SHOWN {
                text.push_str("...");
            }
            match header.get(i).filter(|h| !h.is_empty()) {
                Some(h) => format!("{h}: {text:?}"),
                None => format!("{text:?}"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `revision-log.row-removed`: on a `--base` run, every row a changed record's
/// declared log had at the merge base is in its log now, as many times as it
/// was there. `base` is `None` when there is no base to judge by: no `--base`,
/// or `--base HEAD`, where a row may be the branch's own.
pub fn revision_log_row_removed(
    records: &[Record],
    config: &Config,
    full_text: &HashMap<PathBuf, String>,
    base: Option<&BaseLogs>,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_REVISION_LOG_ROW_REMOVED;
    let Some(base) = base else {
        return not_applicable(RULE_ID);
    };
    let renamed: Vec<(String, String)> = base
        .renamed
        .iter()
        .filter_map(|(old, new)| renamed_text(old, new))
        .collect();
    let mut findings = Vec::new();
    let (population, examined) = census_records(
        PopulationUnit::Record,
        records.iter().collect(),
        |record| record.path.clone(),
        |record| {
            if base.unreadable.contains(&record.path) {
                return Outcome::Unreadable;
            }
            let Some(then) = base.texts.get(&record.path) else {
                return Outcome::Absent;
            };
            let id = config.revision_log_id(&record.record_type);
            let then = table(then, base.ids.get(&record.path).unwrap_or(&id));
            let Some(then) = then.filter(|t| !t.rows.is_empty()) else {
                return Outcome::Absent;
            };
            let Some(now) = full_text.get(&record.path) else {
                return Outcome::Unreadable;
            };
            let found = |variant, line, message| {
                Finding::new(
                    RULE_ID,
                    FindingSeverity::Error,
                    record.path.clone(),
                    ActionSource::new(variant).section(id.name()),
                    message,
                )
                .at_opt(line)
            };
            let now = table(now, &id);
            let Some(now) = now.as_ref().filter(|t| !t.rows.is_empty()) else {
                findings.push(found(
                    "revision-log-removed",
                    now.map(|t| t.line),
                    format!(
                        "the revision log had {} {} at the merge base and has none now (it is found by {}); put the log back as it was",
                        then.rows.len(),
                        if then.rows.len() == 1 { "row" } else { "rows" },
                        id.describe()
                    ),
                ));
                return Outcome::Examined;
            };
            let shape = config.revision_log_shape(&record.record_type);
            let comparison = Comparison {
                columns: paired_columns(&then.header, &now.header),
                whole: then.header == now.header,
                base: &then,
                head: now,
                renamed: &renamed,
                classes: &shape.classes,
                class_at: match &shape.class_column {
                    Some(name) => now.header.iter().position(|h| h == name),
                    None => now.header.len().checked_sub(1),
                },
            };
            for (row, left) in comparison.removed() {
                let what = if left {
                    "is in the log fewer times than at the merge base"
                } else {
                    "was in the log at the merge base and is not now"
                };
                findings.push(found(
                    "revision-log-row-removed",
                    Some(now.line),
                    format!(
                        "the revision-log row ({}) {what}; put it back as it was, and add a row to correct what it says (a row edited in place counts as removed)",
                        named(&then.header, row)
                    ),
                ));
            }
            Outcome::Examined
        },
    );
    (RuleExecution::ran(RULE_ID, population, examined), findings)
}
