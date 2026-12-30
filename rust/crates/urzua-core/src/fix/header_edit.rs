//! The one way a command writes a header field: on the field's own line inside
//! the header the engine reads, matched by the value the parser read, and read
//! back before the text is handed to the caller (`BUG-307`).

use super::{is_empty_yaml_value, value_with_ids};
use crate::config::{Config, RevisionLogId, RevisionLogShape};
use crate::document_model::FieldsSource;
use crate::header::{Header, HeaderShape};
use crate::line_edit::LineDoc;

/// How the records of one type are read and logged, for a command that writes
/// into one.
#[derive(Debug, Clone)]
pub struct RecordForm {
    pub log_id: RevisionLogId,
    pub log_shape: RevisionLogShape,
    pub log_required: bool,
    pub(super) shape: HeaderShape,
    pub(super) fields: Option<FieldsSource>,
}

impl Default for RecordForm {
    fn default() -> Self {
        RecordForm {
            log_id: Default::default(),
            log_shape: Default::default(),
            log_required: true,
            shape: Default::default(),
            fields: None,
        }
    }
}

impl RecordForm {
    /// The form of `record_type`, or the engine's defaults for a type the
    /// configuration does not declare.
    pub fn of(config: &Config, record_type: &str) -> Self {
        let Some(declared) = config.record_types.get(record_type) else {
            return Self::default();
        };
        RecordForm {
            log_id: declared.revision_log_id(),
            log_shape: declared.revision_log_shape(),
            log_required: declared.revision_log_required(),
            shape: declared.header_shape,
            fields: crate::document_model::record_model(record_type, declared)
                .ok()
                .and_then(|m| m.fields),
        }
    }

    /// Whether a write into `content` records no revision row: the record has no
    /// log and its type requires none. A log that is there always takes the row.
    pub fn takes_no_row(&self, content: &str) -> bool {
        !self.log_required
            && crate::rules::find_revision_log_entries(content, &self.log_id, &self.log_shape)
                .is_none()
    }

    pub fn header(&self, content: &str) -> Header {
        crate::record::read_header(content, self.shape, self.fields)
    }
}

/// `content` with `field: value` added as the first field of its header.
pub fn add_first_field(
    content: &str,
    form: &RecordForm,
    field: &str,
    value: &str,
) -> Result<String, String> {
    let mut edit = HeaderEdit::open(content, form);
    let (first, _) = edit.region.ok_or("the record has no header")?;
    edit.doc.insert_after(first, format!("{field}: {value}"));
    edit.expected.push((field.to_string(), value.to_string()));
    edit.finish()
}

/// `content` with `field: value` in its header: a field that states nothing is
/// filled, and an absent one is added.
pub fn fill_field(
    content: &str,
    form: &RecordForm,
    field: &str,
    value: &str,
) -> Result<String, String> {
    let mut edit = HeaderEdit::open(content, form);
    match edit.value(field) {
        Some("") => edit.set_plain(field, value)?,
        Some(_) => return Err(format!("'{field}:' already states a value")),
        None => edit.add(field, value)?,
    }
    edit.finish()
}

/// The text of one value on its field's line, between byte `start` and `end`.
struct Site {
    line: usize,
    start: usize,
    end: usize,
}

/// Whether an edit keeps the spacing between the colon and the value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gap {
    Kept,
    One,
}

/// A record's text being edited, with what its header must read when done.
/// `doc` is open to edits of the body; a header field is changed only through
/// the methods here, and [`HeaderEdit::finish`] refuses text whose header reads
/// anything else.
pub(crate) struct HeaderEdit<'a> {
    pub(crate) doc: LineDoc,
    form: &'a RecordForm,
    region: Option<(usize, usize)>,
    expected: Vec<(String, String)>,
}

impl<'a> HeaderEdit<'a> {
    pub(crate) fn open(content: &str, form: &'a RecordForm) -> Self {
        let header = form.header(content);
        HeaderEdit {
            doc: LineDoc::parse(content),
            form,
            region: header.region,
            expected: pairs(&header),
        }
    }

    pub(crate) fn value(&self, field: &str) -> Option<&str> {
        self.expected
            .iter()
            .find(|(k, _)| k == field)
            .map(|(_, v)| v.as_str())
    }

    /// The names of the header's fields.
    pub(crate) fn fields(&self) -> Vec<String> {
        self.expected.iter().map(|(k, _)| k.clone()).collect()
    }

    /// The last line of the header; `0` for a record with none.
    pub(crate) fn header_end(&self) -> usize {
        self.region.map_or(0, |(_, last)| last)
    }

    /// Takes `text` as the edited record, in whose header the field written on
    /// line `at` reads what `value` makes of it and every other as it did.
    pub(crate) fn rewrite(&mut self, text: &str, at: usize, value: impl Fn(&str) -> String) {
        let field = self
            .fields()
            .into_iter()
            .find(|f| self.line_of(f) == Some(at));
        if let Some(field) = field {
            let edited = value(self.value(&field).unwrap_or_default());
            self.expect(&field, &edited);
        }
        self.doc = LineDoc::parse(text);
    }

    /// The edited text, or why its header does not read as every edit meant.
    pub(crate) fn finish(self) -> Result<String, String> {
        let text = self.doc.to_string();
        self.check(&text)?;
        Ok(text)
    }

    fn check(&self, text: &str) -> Result<(), String> {
        let header = self.form.header(text);
        let mut read = pairs(&header);
        let mut expected = self.expected.clone();
        read.sort();
        expected.sort();
        if read == expected {
            return Ok(());
        }
        let differs = expected
            .iter()
            .find(|e| !read.contains(e))
            .or_else(|| read.iter().find(|r| !expected.contains(r)));
        Err(match (&header.parse_error, differs) {
            (Some(e), _) => format!("the edit would leave a header that cannot be read ({e})"),
            (None, Some((field, _))) => format!(
                "the edit would not read back as written: '{field}' would read '{}'; write it as one plain `{field}: value` line first",
                header.get(field).unwrap_or_default()
            ),
            (None, None) => "the edit would write a header field twice".to_string(),
        })
    }

    /// Replaces the value `stated` of `field` by `value`, keeping its quotes
    /// and a comment after it.
    pub(crate) fn set(&mut self, field: &str, stated: &str, value: &str) -> Result<(), String> {
        if self.value(field).map(str::trim) != Some(stated.trim()) {
            return Err(format!(
                "could not find a '{field}:' line stating {} to edit -- the record may have changed since detect ran",
                super::describe_stated(stated)
            ));
        }
        self.overwrite(field, value, Gap::Kept)
    }

    /// Writes `value` over whatever `field` states, as a plain value.
    pub(crate) fn set_plain(&mut self, field: &str, value: &str) -> Result<(), String> {
        self.replace_token(field, &[value.to_string()], value, Gap::One)
    }

    fn overwrite(&mut self, field: &str, value: &str, gap: Gap) -> Result<(), String> {
        let site = self.one_line(field)?;
        let line = self.doc.line(site.line).unwrap_or_default();
        let mut written = vec![value.to_string(), single_quoted(value)];
        match line[site.start..site.end].chars().next() {
            Some('\'') => written.insert(0, single_quoted(value)),
            Some('"') => written.insert(0, double_quoted(value)),
            _ => {}
        }
        self.replace_token(field, &written, value, gap)
    }

    /// Writes the first of `written` that reads back as `value` in the place
    /// of the field's value.
    fn replace_token(
        &mut self,
        field: &str,
        written: &[String],
        value: &str,
        gap: Gap,
    ) -> Result<(), String> {
        let site = self.one_line(field)?;
        let line = self.doc.line(site.line).unwrap_or_default().to_string();
        let colon = line.find(':').map_or(0, |i| i + 1);
        let gap = match &line[colon..site.start] {
            spaces if gap == Gap::Kept && !spaces.is_empty() => spaces,
            _ => " ",
        };
        let comment = Some(&line[site.end..]).filter(|t| !t.trim().is_empty());
        self.expect(field, value);
        self.first_that_reads(written, |doc, token| {
            let text = format!("{}{gap}{token}{}", &line[..colon], comment.unwrap_or(""));
            doc.replace_line(site.line, text);
        })
    }

    /// Makes `edit` with the first of `written` after which the header reads
    /// as expected.
    fn first_that_reads(
        &mut self,
        written: &[String],
        edit: impl Fn(&mut LineDoc, &str),
    ) -> Result<(), String> {
        let mut refusal = String::new();
        for token in written {
            let mut doc = self.doc.clone();
            edit(&mut doc, token);
            match self.check(&doc.to_string()) {
                Ok(()) => {
                    self.doc = doc;
                    return Ok(());
                }
                Err(e) if refusal.is_empty() => refusal = e,
                Err(_) => {}
            }
        }
        Err(refusal)
    }

    /// Adds `field: value` as the last line of a front-matter header. Fails when
    /// the record has none, or already writes the field (it changed since
    /// detect ran).
    pub(crate) fn add(&mut self, field: &str, value: &str) -> Result<(), String> {
        self.add_written(field, &[value.to_string(), single_quoted(value)], value)
    }

    fn add_written(&mut self, field: &str, written: &[String], value: &str) -> Result<(), String> {
        let closing = self.front_matter_end().ok_or_else(|| {
            format!(
                "could not add '{field}:' -- the record has no YAML frontmatter that can be read"
            )
        })?;
        if self.value(field).is_some() {
            return Err(format!(
                "'{field}:' is now written in the record -- it changed since detect ran"
            ));
        }
        self.expect(field, value);
        self.first_that_reads(written, |doc, token| {
            doc.insert_after(closing - 1, format!("{field}: {token}"));
        })
    }

    /// Appends `ids` to `field` in the form it is written in: a flow list
    /// `[a]`, a block list of `- a` lines, a quoted scalar or a plain one; a
    /// value that states nothing becomes the ids. Fails when the field is gone
    /// or already names one of the ids (it changed since detect).
    pub(crate) fn append_ids(&mut self, field: &str, ids: &[String]) -> Result<(), String> {
        let changed = || format!("the record's '{field}:' changed since detect ran");
        let stated = self.value(field).ok_or_else(changed)?.trim().to_string();
        let present = crate::rules::extract_references(&stated);
        let names = |id: &String| {
            let id = crate::values::RecordId::new(id);
            present
                .iter()
                .any(|p| crate::values::RecordId::new(p) == id)
        };
        if ids.iter().any(names) {
            return Err(changed());
        }
        let borrowed: Vec<&str> = ids.iter().map(String::as_str).collect();
        let value = value_with_ids(&stated, &borrowed).ok_or_else(changed)?;
        if let Some((last, indent)) = self.block_list(field) {
            for (i, id) in ids.iter().enumerate() {
                self.doc.insert_after(last + i, format!("{indent}- {id}"));
            }
            self.expect(field, &value);
            return Ok(());
        }
        let site = self.one_line(field)?;
        let line = self.doc.line(site.line).unwrap_or_default();
        let written = with_ids_written(&line[site.start..site.end], &ids.join(", "));
        self.replace_token(field, &[written], &value, Gap::One)
    }

    /// Adds evidence `entries` to `field`, which becomes a quoted value when it
    /// stated nothing or is new. A value over several lines, a block scalar and
    /// one with a comment after it are refused: adding to them would rewrite
    /// more than the entries.
    pub(crate) fn append_entries(&mut self, field: &str, entries: &str) -> Result<(), String> {
        let Some(stated) = self.value(field).map(|v| v.trim().to_string()) else {
            return self.add_written(field, &[single_quoted(entries)], entries);
        };
        let by_hand = |why: &str| format!("'{field}' {why}; add {entries} to it by hand");
        let site = self
            .site(field)
            .filter(|s| self.last_line(s.line) == s.line)
            .ok_or_else(|| by_hand("spans several lines"))?;
        let line = self.doc.line(site.line).unwrap_or_default();
        if !line[site.end..].trim().is_empty() {
            return Err(by_hand("ends in a comment"));
        }
        let token = &line[site.start..site.end];
        if is_empty_yaml_value(&stated) || matches!(stated.as_str(), "—" | "-" | "–") {
            return self.replace_token(field, &[single_quoted(entries)], entries, Gap::One);
        }
        let written = match quote_of(token) {
            Some(q) => {
                let quoted = if q == '"' {
                    double_quoted
                } else {
                    single_quoted
                };
                let entries = quoted(entries);
                format!("{}, {}", &token[..token.len() - 1], &entries[1..])
            }
            None => format!("{token}, {entries}"),
        };
        let value = format!("{stated}, {entries}");
        self.replace_token(field, &[written], &value, Gap::One)
    }

    /// Applies `edit` to the text of `field`'s value, on every line it is
    /// written on, leaving comments alone; `false` when the value holds nothing
    /// `edit` changes.
    pub(crate) fn edit_value(
        &mut self,
        field: &str,
        edit: impl Fn(&str) -> Option<String>,
    ) -> Result<bool, String> {
        let Some(value) = self.value(field).and_then(&edit) else {
            return Ok(false);
        };
        let at = self.line_of(field).ok_or_else(|| {
            format!("could not find the '{field}' line to edit: a quoted or flow-style key is edited by hand")
        })?;
        let first = self.doc.line(at).unwrap_or_default();
        let colon = first.find(':').map_or(0, |i| i + 1);
        let block = first[colon..].trim_start().starts_with(['>', '|']);
        for n in at..=self.last_line(at) {
            let line = self.doc.line(n).unwrap_or_default().to_string();
            let from = if n == at { colon } else { 0 };
            let to = match block {
                true => line.len(),
                false => value_range(&line, from).1,
            };
            if let Some(edited) = edit(&line[from..to]) {
                let text = format!("{}{edited}{}", &line[..from], &line[to..]);
                self.doc.replace_line(n, text);
            }
        }
        self.expect(field, &value);
        self.check(&self.doc.to_string())?;
        Ok(true)
    }

    /// The closing `---` line of a front-matter header.
    fn front_matter_end(&self) -> Option<usize> {
        let opens = |l: &str| l.trim_start_matches('\u{feff}').trim_end() == "---";
        let (first, last) = self.region?;
        (first == 1 && self.doc.line(1).is_some_and(opens)).then_some(last)
    }

    fn expect(&mut self, field: &str, value: &str) {
        let value = value.trim().to_string();
        match self.expected.iter_mut().find(|(k, _)| k == field) {
            Some((_, v)) => *v = value,
            None => self.expected.push((field.to_string(), value)),
        }
    }

    /// The line inside the header `field` is written on: an unindented one is
    /// the top-level key, an indented one of the same name only a fallback.
    fn line_of(&self, field: &str) -> Option<usize> {
        let (first, last) = self.region?;
        let is_key = |line: &str| {
            line.strip_prefix(field)
                .and_then(|r| r.strip_prefix(':'))
                .is_some_and(|r| r.is_empty() || r.starts_with([' ', '\t']))
        };
        let find = |indented: bool| {
            (first..=last).find(|&n| {
                self.doc
                    .line(n)
                    .is_some_and(|l| is_key(if indented { l.trim_start() } else { l }))
            })
        };
        find(false).or_else(|| find(true))
    }

    /// The place of `field`'s value when its line alone reads as that value.
    fn site(&self, field: &str) -> Option<Site> {
        let at = self.line_of(field)?;
        let line = self.doc.line(at)?;
        let stated = self.value(field)?;
        let colon = line.find(':')? + 1;
        let (start, end) = value_range(line, colon);
        let whole = (start, line.trim_end().len().max(start));
        [(start, end), whole]
            .into_iter()
            .find(|&(start, end)| {
                let alone = format!("---\n{field}: {}\n---\n", &line[start..end]);
                self.form.header(&alone).get(field).map(str::trim) == Some(stated)
            })
            .map(|(start, end)| Site {
                line: at,
                start,
                end,
            })
    }

    fn one_line(&self, field: &str) -> Result<Site, String> {
        self.site(field).ok_or_else(|| {
            format!("could not find '{field}' written as one `{field}: value` line of the header (a quoted key, or a value over several lines): edit it by hand")
        })
    }

    /// The last line of the value that starts on line `at`: indented lines and
    /// block list items belong to it.
    fn last_line(&self, at: usize) -> usize {
        let belongs = |l: &str| l.starts_with([' ', '\t']) || l.starts_with("- ");
        (at + 1..self.front_matter_end().unwrap_or(at))
            .take_while(|&n| self.doc.line(n).is_some_and(belongs))
            .last()
            .unwrap_or(at)
    }

    /// The last item of `field`'s block list and the items' indentation.
    fn block_list(&self, field: &str) -> Option<(usize, String)> {
        let at = self.line_of(field)?;
        let line = self.doc.line(at)?;
        let (start, end) = value_range(line, line.find(':')? + 1);
        if start != end {
            return None;
        }
        (at + 1..=self.last_line(at))
            .map_while(|n| {
                let line = self.doc.line(n)?;
                let body = line.trim_start();
                body.starts_with("- ")
                    .then(|| (n, line[..line.len() - body.len()].to_string()))
            })
            .last()
    }
}

fn pairs(header: &Header) -> Vec<(String, String)> {
    header
        .fields
        .iter()
        .map(|f| (f.key.to_string(), f.value.trim().to_string()))
        .collect()
}

/// The YAML scalar of `line` from byte `from` on, as a byte range that leaves
/// out the spacing before it and a comment after it. A line with no value has
/// an empty range: before its comment, else at its end.
pub(crate) fn value_range(line: &str, from: usize) -> (usize, usize) {
    let rest = &line[from..];
    let start = from + (rest.len() - rest.trim_start().len());
    let value = &line[start..];
    let comment = |text: &str| text.is_empty() || text.starts_with([' ', '\t']);
    if let Some(end) = quoted_len(value).filter(|&n| comment(&value[n..])) {
        return (start, start + end);
    }
    let end = value
        .char_indices()
        .find(|&(i, c)| c == '#' && (i == 0 || value[..i].ends_with([' ', '\t'])))
        .map_or(value.len(), |(i, _)| i);
    if end == 0 && !value.is_empty() {
        return (from, from);
    }
    (start, start + value[..end].trim_end().len())
}

/// The length of the quoted scalar `text` begins with, its quotes included.
fn quoted_len(text: &str) -> Option<usize> {
    let quote = text.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' if quote == '"' => {
                chars.next();
            }
            '\'' if quote == '\'' && chars.peek().is_some_and(|(_, n)| *n == '\'') => {
                chars.next();
            }
            c if c == quote => return Some(i + 1),
            _ => {}
        }
    }
    None
}

fn quote_of(token: &str) -> Option<char> {
    (quoted_len(token) == Some(token.len())).then(|| token.chars().next())?
}

fn single_quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn double_quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `token` with `ids` added, in the form it is written in.
fn with_ids_written(token: &str, ids: &str) -> String {
    let states_nothing = |v: &str| is_empty_yaml_value(v) || crate::values::is_no_value_sentinel(v);
    if states_nothing(token) {
        ids.to_string()
    } else if let Some(inner) = token.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        match inner.trim() {
            "" => format!("[{ids}]"),
            inner => format!("[{inner}, {ids}]"),
        }
    } else if let Some(q) = quote_of(token) {
        match token[1..token.len() - 1].trim() {
            inner if states_nothing(inner) => format!("{q}{ids}{q}"),
            inner => format!("{q}{inner}, {ids}{q}"),
        }
    } else {
        format!("{token}, {ids}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefix_lines() -> RecordForm {
        RecordForm {
            fields: Some(FieldsSource::PrefixLines),
            ..Default::default()
        }
    }

    fn set(form: &RecordForm, text: &str, from: &str, to: &str) -> Result<String, String> {
        let mut edit = HeaderEdit::open(text, form);
        edit.set("Status", from, to)?;
        edit.finish()
    }

    fn append(text: &str) -> Result<String, String> {
        let form = RecordForm::default();
        let mut edit = HeaderEdit::open(text, &form);
        edit.append_ids("Links", &["ADR-2".to_string()])?;
        edit.finish()
    }

    /// Verifies: BUG-307
    #[test]
    fn a_value_is_replaced_on_its_own_header_line_and_the_rest_of_the_line_is_kept() {
        for (line, stated, want) in [
            ("Status: Planned", "Planned", "Status: Done"),
            ("Status:   Planned", "Planned", "Status:   Done"),
            ("Status: Planned # c", "Planned", "Status: Done # c"),
            ("Status: Planned\t# c", "Planned", "Status: Done\t# c"),
            ("Status: 'Planned' # c", "Planned", "Status: 'Done' # c"),
            ("Status: a#b", "a#b", "Status: Done"),
            ("Status: 'a # b'", "a # b", "Status: 'Done'"),
            ("Status: 'It''s planned'", "It's planned", "Status: 'Done'"),
            (r#"Status: "say \"x\"""#, "say \"x\"", "Status: \"Done\""),
            (
                r#"Status: "caf\u00e9" # c"#,
                "caf\u{e9}",
                "Status: \"Done\" # c",
            ),
            ("Status: # c", "", "Status: Done # c"),
            ("Status: ~ # c", "", "Status: Done # c"),
            ("Status:", "", "Status: Done"),
            ("  Status: Planned", "Planned", "  Status: Done"),
        ] {
            for eol in ["\n", "\r\n"] {
                let body = format!("---\n# T\n\n{line}\nStatus: {stated}\n");
                let text = format!("---\n{line}\n{body}").replace('\n', eol);
                let want = format!("---\n{want}\n{body}").replace('\n', eol);
                assert_eq!(
                    set(&RecordForm::default(), &text, stated, "Done").as_ref(),
                    Ok(&want),
                    "{line}"
                );
            }
        }
    }

    /// Verifies: BUG-307
    #[test]
    fn a_value_the_edit_cannot_place_is_refused_and_a_body_line_is_never_taken() {
        for line in [
            "\"Status\": Planned",
            "Status : Planned",
            "{Status: Planned}",
            "Status: >-\n  Planned",
            "Status:\n  Planned",
        ] {
            let text = format!("---\n{line}\n---\n# T\n\nStatus: Planned\n");
            let result = set(&RecordForm::default(), &text, "Planned", "Done");
            assert!(result.is_err(), "{result:?}");
        }
        let err = set(
            &RecordForm::default(),
            "# T\n\nStatus: Planned\n",
            "Planned",
            "Done",
        );
        assert!(err.is_err());
    }

    /// Verifies: BUG-307
    #[test]
    fn a_value_that_needs_quotes_is_quoted() {
        for value in ["a: b", "a # b", "null", "[x]", "- x", "1.0", "It's"] {
            let text = "---\nStatus: Planned\n---\n";
            let out = set(&RecordForm::default(), text, "Planned", value).unwrap();
            assert_eq!(
                crate::header::parse(&out).get("Status"),
                Some(value),
                "{out}"
            );
        }
    }

    /// Verifies: BUG-307
    #[test]
    fn a_prefix_line_field_is_edited_before_the_first_section_only() {
        let form = prefix_lines();
        for (line, stated) in [
            ("Status: Planned", "Planned"),
            ("Status: Planned # c", "Planned # c"),
            ("Status: 'Planned'", "'Planned'"),
        ] {
            let text = |l: &str| format!("# T\n\nDate: 2026-01-01\n{l}\n\n## Context\n\n{line}\n");
            assert_eq!(
                set(&form, &text(line), stated, "Done"),
                Ok(text("Status: Done"))
            );
        }
        let below = "# T\n\nDate: 2026-01-01\n\n## Context\n\nStatus: Planned\n";
        assert!(set(&form, below, "Planned", "Done").is_err());
    }

    /// Verifies: BUG-307
    #[test]
    fn ids_are_appended_in_the_form_the_field_is_written_in() {
        for (field, want) in [
            ("Links: ADR-1", "Links: ADR-1, ADR-2"),
            ("Links: ADR-1 # c", "Links: ADR-1, ADR-2 # c"),
            ("Links: # none yet", "Links: ADR-2 # none yet"),
            (
                "Links: 'ADR-1' # not ADR-2",
                "Links: 'ADR-1, ADR-2' # not ADR-2",
            ),
            ("Links: [ADR-1] # c", "Links: [ADR-1, ADR-2] # c"),
            ("Links: []", "Links: [ADR-2]"),
            ("Links:\n  - ADR-1", "Links:\n  - ADR-1\n  - ADR-2"),
            ("Links:\n- ADR-1", "Links:\n- ADR-1\n- ADR-2"),
            ("Links: # c\n  - ADR-1", "Links: # c\n  - ADR-1\n  - ADR-2"),
        ] {
            let text = |f: &str| format!("---\nA: b\n{f}\nZ: y\n---\n# T\n\nLinks: ADR-1\n");
            assert_eq!(append(&text(field)), Ok(text(want)), "{field}");
        }
        for field in [
            "Links: >-\n  ADR-1",
            "\"Links\": ADR-1",
            "Links: ADR-1,\n  ADR-3",
        ] {
            assert!(append(&format!("---\n{field}\n---\n")).is_err(), "{field}");
        }
    }

    /// Verifies: BUG-307
    #[test]
    fn a_field_is_added_or_filled_once() {
        let form = RecordForm::default();
        let fill = |text: &str| fill_field(text, &form, "On", "2026-01-01");
        assert_eq!(
            fill("---\nA: b\n---\n"),
            Ok("---\nA: b\nOn: 2026-01-01\n---\n".to_string())
        );
        assert_eq!(
            fill("---\nOn: null # c\nA: b\n---\n"),
            Ok("---\nOn: 2026-01-01 # c\nA: b\n---\n".to_string())
        );
        for text in ["---\n\"On\": x\n---\n", "---\n{A: b}\n---\n", "# T\n"] {
            assert!(fill(text).is_err(), "{text}");
            let first = add_first_field(text, &form, "On", "2026-01-01");
            assert!(first.is_err(), "{first:?}");
        }
        assert_eq!(
            add_first_field("---\nA: b\n---\n", &form, "On", "1"),
            Ok("---\nOn: 1\nA: b\n---\n".to_string())
        );
    }

    /// Headers drawn at random, each written once per operation: the result is
    /// a refusal or a text that differs only in the header line written and
    /// reads as meant.
    ///
    /// Verifies: BUG-307
    #[test]
    fn a_random_header_is_written_as_meant_or_refused() {
        const VALUES: [&str; 16] = [
            "Planned",
            "'Planned'",
            "\"Planned\"",
            "Planned # c",
            "'It''s' # 'q'",
            "\"a \\\" # b\" # c",
            "[Planned, x]",
            "",
            "# c",
            "~",
            ">-\n  Planned",
            "'Planned\n  Planned'",
            "Planned\n  Planned",
            "{Status: Planned}",
            "1.10",
            "|\n  Status: Planned\n  # c",
        ];
        const KEYS: [&str; 5] = ["Status", "\"Status\"", "Status-of", "A", "Meta:\n  Status"];
        let mut seed = 7u64;
        let mut draw = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let (mut written, mut refused) = (0, 0);
        for _ in 0..4000 {
            let lines: String = (0..1 + draw(4))
                .map(|_| format!("{}: {}\n", KEYS[draw(5)], VALUES[draw(16)]))
                .collect();
            let body = format!("---\n# T\n\n{lines}Status: Planned\n");
            let text = format!("---\n{lines}{body}");
            let form = RecordForm::default();
            let before = form.header(&text);
            let Some(stated) = before.get("Status").map(str::to_string) else {
                assert!(set(&form, &text, "Planned", "Done").is_err(), "{text}");
                continue;
            };
            let Ok(out) = set(&form, &text, &stated, "Done") else {
                refused += 1;
                continue;
            };
            written += 1;
            assert!(out.ends_with(&body), "{text}\n=>\n{out}");
            let after = form.header(&out);
            for field in &before.fields {
                let want = match field.key.as_str() {
                    "Status" => "Done",
                    _ => field.value.trim(),
                };
                let read = after.get(field.key.as_str()).map(str::trim);
                assert_eq!(read, Some(want), "{text}\n=>\n{out}");
            }
            let changed = text
                .lines()
                .zip(out.lines())
                .filter(|(a, b)| a != b)
                .count();
            assert_eq!(
                (changed, out.lines().count()),
                (1, text.lines().count()),
                "{out}"
            );
            assert_eq!(
                text.matches("# c").count(),
                out.matches("# c").count(),
                "{out}"
            );
        }
        assert!(
            written > 400 && refused > 100,
            "{written} written, {refused} refused"
        );
    }
}
