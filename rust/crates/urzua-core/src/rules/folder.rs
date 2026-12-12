//! Rules over `layout: folder` record types (`ADR-111`): a folder under a
//! type's directory that holds no entry file, and the attachments of a folder
//! record, read against the markdown links its files make.

use super::*;
use crate::report::{census, Outcome};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The folders of every `layout: folder` type's directories that hold a
/// tracked file: each is a record folder (it holds the entry file) or lacks
/// one. A folder inside a record folder belongs to that record, and under
/// `recursive` a folder holding only folders groups records and is neither.
fn record_area_folders<'c>(
    config: &'c Config,
    live: &[PathBuf],
) -> BTreeMap<PathBuf, (bool, &'c str)> {
    let records: HashSet<&Path> = live
        .iter()
        .filter(|p| config.governs_path(p))
        .filter_map(|p| p.parent())
        .collect();
    let mut out: BTreeMap<PathBuf, (bool, &str)> = BTreeMap::new();
    for type_config in config.record_types.values() {
        let Some(entry) = type_config.folder_entry() else {
            continue;
        };
        for path in live {
            let Some(dir) = type_config
                .all_dirs()
                .map(Path::new)
                .find(|d| path.starts_with(d))
            else {
                continue;
            };
            let Ok(below) = path.strip_prefix(dir) else {
                continue;
            };
            if below.components().count() < 2 {
                continue;
            }
            let inside_record = path
                .ancestors()
                .skip(1)
                .take_while(|a| *a != dir)
                .find(|a| records.contains(a));
            let folder = match inside_record {
                Some(record) => record.to_path_buf(),
                None if type_config.recursive => match path.parent() {
                    Some(parent) => parent.to_path_buf(),
                    None => continue,
                },
                None => match below.components().next() {
                    Some(first) => dir.join(first),
                    None => continue,
                },
            };
            let is_record = records.contains(folder.as_path());
            out.insert(folder, (is_record, entry));
        }
    }
    out
}

/// The paths directly in a `layout: folder` type's directory, keyed by that
/// directory: no record reads them. Git tracks a symlinked folder as one such
/// path, since discovery never enters it. A file `exclude_files` names is left out.
fn loose_paths<'c>(
    config: &'c Config,
    live: &[PathBuf],
) -> BTreeMap<PathBuf, Vec<(PathBuf, &'c str)>> {
    let mut out: BTreeMap<PathBuf, Vec<(PathBuf, &str)>> = BTreeMap::new();
    for type_config in config.record_types.values() {
        let Some(entry) = type_config.folder_entry() else {
            continue;
        };
        for dir in type_config.all_dirs().map(Path::new) {
            let held: Vec<&PathBuf> = live.iter().filter(|p| p.starts_with(dir)).collect();
            if held.is_empty() {
                continue;
            }
            let loose = out.entry(dir.to_path_buf()).or_default();
            for path in held.into_iter().filter(|p| p.parent() == Some(dir)) {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !type_config.excludes(name) {
                    loose.push((path.clone(), entry));
                }
            }
        }
    }
    out
}

/// A folder under a `layout: folder` type's directory that holds no entry
/// file is reported, naming the folder (`ADR-111` point 1), and so is a path
/// directly in the directory, outside every record folder.
pub fn folder_entry_missing(config: &Config, live: &[PathBuf]) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_FOLDER_ENTRY_MISSING;
    let folders = record_area_folders(config, live);
    let loose = loose_paths(config, live);
    let candidates: Vec<&PathBuf> = folders.keys().chain(loose.keys()).collect();
    let population = census(PopulationUnit::Folder, candidates, |_| Outcome::Examined);
    let mut findings: Vec<Finding> = folders
        .iter()
        .filter(|(_, (is_record, _))| !is_record)
        .map(|(folder, (_, entry))| {
            Finding::new(
                RULE_ID,
                FindingSeverity::Error,
                folder.clone(),
                ActionSource::new("folder-entry-missing"),
                format!(
                    "is a folder in a `layout: folder` record directory without the entry file `{entry}`, so it is no record and none of its files is read; add `{entry}` or move the folder out of the directory"
                ),
            )
        })
        .collect();
    for (dir, paths) in &loose {
        for (path, entry) in paths {
            findings.push(Finding::new(
                RULE_ID,
                FindingSeverity::Error,
                dir.clone(),
                ActionSource::new("folder-entry-missing"),
                format!(
                    "holds `{}` directly, outside any record folder, so no record reads it (a symlinked folder is not entered); move it into a folder of its own holding `{entry}`, or out of the directory",
                    path.display()
                ),
            ));
        }
    }
    let examined: Vec<PathBuf> = folders
        .iter()
        .filter(|(_, (is_record, _))| *is_record)
        .map(|(folder, (_, entry))| folder.join(entry))
        .collect();
    (RuleExecution::ran(RULE_ID, population, examined), findings)
}

/// One folder record's attachments and the references its markdown files
/// make into its folder.
struct FolderRecord<'a> {
    record: &'a Record,
    attachments: BTreeSet<PathBuf>,
    /// (the file holding the link, the folder path it resolves to).
    references: Vec<(PathBuf, PathBuf)>,
    /// (the file naming it, the attachment or folder of attachments) for
    /// each path written outside a link, in prose or code, that names one.
    mentions: Vec<(PathBuf, PathBuf)>,
}

fn folder_records<'a>(
    records: &'a [Record],
    full_text: &HashMap<PathBuf, String>,
    live: &[PathBuf],
    read_text: &dyn Fn(&str) -> crate::locator::SharedText,
) -> Vec<FolderRecord<'a>> {
    let record_folders: HashSet<&Path> =
        records.iter().filter_map(|r| r.folder.as_deref()).collect();
    let mut out = Vec::new();
    for record in records {
        let Some(folder) = record.folder.as_deref() else {
            continue;
        };
        let attachments: BTreeSet<PathBuf> = live
            .iter()
            .filter(|p| p.starts_with(folder) && **p != record.path)
            .filter(|p| p.ancestors().skip(1).find(|a| record_folders.contains(a)) == Some(folder))
            .cloned()
            .collect();
        let mut references = Vec::new();
        let mut mentions = Vec::new();
        let mut read = |file: &Path, text: &str| {
            let base = file.parent().unwrap_or(folder);
            for target in markdown_link_targets(text) {
                if let Some(resolved) = resolve_relative(base, &target) {
                    if resolved.starts_with(folder) && resolved != folder {
                        references.push((file.to_path_buf(), resolved));
                    }
                }
            }
            for token in path_tokens(text) {
                let Some(resolved) = resolve_relative(base, token) else {
                    continue;
                };
                if resolved != folder
                    && resolved.starts_with(folder)
                    && attachments.iter().any(|a| a.starts_with(&resolved))
                {
                    mentions.push((file.to_path_buf(), resolved));
                }
            }
        };
        if let Some(text) = full_text.get(&record.path) {
            read(&record.path, text);
        }
        for attachment in attachments.iter().filter(|p| is_markdown(p)) {
            if let crate::locator::FileText::Text(text) = &*read_text(&attachment.to_string_lossy())
            {
                read(attachment, text);
            }
        }
        out.push(FolderRecord {
            record,
            attachments,
            references,
            mentions,
        });
    }
    out
}

fn is_markdown(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .and_then(crate::record::strip_md_extension)
        .is_some()
}

/// A body reference to a file in a folder record's folder that is not there
/// is reported, naming the reference and the file making it (`ADR-111`).
pub fn folder_attachment_missing(
    records: &[Record],
    full_text: &HashMap<PathBuf, String>,
    live: &[PathBuf],
    read_text: &dyn Fn(&str) -> crate::locator::SharedText,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_FOLDER_ATTACHMENT_MISSING;
    let folder_records = folder_records(records, full_text, live, read_text);
    let live: HashSet<&Path> = live.iter().map(PathBuf::as_path).collect();
    let mut findings = Vec::new();
    let candidates: Vec<&FolderRecord<'_>> = folder_records.iter().collect();
    let population = census(
        PopulationUnit::Attachment,
        attachment_slots(&candidates),
        |_| Outcome::Examined,
    );
    for fr in &candidates {
        let mut seen = BTreeSet::new();
        for (from, target) in &fr.references {
            let present =
                live.contains(target.as_path()) || live.iter().any(|p| p.starts_with(target));
            if present || !seen.insert((from.clone(), target.clone())) {
                continue;
            }
            let shown = target
                .strip_prefix(fr.record.folder.as_deref().unwrap_or(Path::new("")))
                .unwrap_or(target);
            let site = if *from == fr.record.path {
                String::new()
            } else {
                format!(" (linked from {})", from.display())
            };
            findings.push(Finding::new(
                RULE_ID,
                FindingSeverity::Error,
                fr.record.path.clone(),
                ActionSource::new("folder-attachment-missing"),
                format!(
                    "references the attachment `{}`{site}, which is not a tracked file in the record's folder {}; add it or correct the link",
                    shown.display(),
                    fr.record.folder.as_deref().unwrap_or(Path::new("")).display()
                ),
            ));
        }
    }
    (
        RuleExecution::ran(RULE_ID, population, with_attachments(&candidates)),
        findings,
    )
}

/// An attachment of a folder record that no markdown link in the record's
/// folder references is reported, naming it (`ADR-111`).
pub fn folder_attachment_unreferenced(
    records: &[Record],
    full_text: &HashMap<PathBuf, String>,
    live: &[PathBuf],
    read_text: &dyn Fn(&str) -> crate::locator::SharedText,
) -> (RuleExecution, Vec<Finding>) {
    const RULE_ID: &str = RULE_FOLDER_ATTACHMENT_UNREFERENCED;
    let folder_records = folder_records(records, full_text, live, read_text);
    let candidates: Vec<&FolderRecord<'_>> = folder_records.iter().collect();
    let population = census(
        PopulationUnit::Attachment,
        attachment_slots(&candidates),
        |_| Outcome::Examined,
    );
    let mut findings = Vec::new();
    for fr in &candidates {
        for attachment in &fr.attachments {
            let referenced = fr
                .references
                .iter()
                .chain(&fr.mentions)
                .any(|(from, target)| from != attachment && attachment.starts_with(target));
            if referenced {
                continue;
            }
            let folder = fr.record.folder.as_deref().unwrap_or(Path::new(""));
            findings.push(Finding::new(
                RULE_ID,
                FindingSeverity::Warning,
                fr.record.path.clone(),
                ActionSource::new("folder-attachment-unreferenced"),
                format!(
                    "has the attachment `{}`, which no file in its folder {} links or names; reference it from the record or remove it",
                    attachment.strip_prefix(folder).unwrap_or(attachment).display(),
                    folder.display()
                ),
            ));
        }
    }
    (
        RuleExecution::ran(RULE_ID, population, with_attachments(&candidates)),
        findings,
    )
}

/// The folder records that hold at least one attachment: the records the
/// attachment rules examined.
fn with_attachments(records: &[&FolderRecord<'_>]) -> Vec<PathBuf> {
    records
        .iter()
        .filter(|r| !r.attachments.is_empty())
        .map(|r| r.record.path.clone())
        .collect()
}

/// Every attachment of every folder record, the population of the
/// attachment rules.
fn attachment_slots<'a>(records: &[&'a FolderRecord<'a>]) -> Vec<&'a PathBuf> {
    records.iter().flat_map(|r| r.attachments.iter()).collect()
}

/// The number of attachments the folder records of `records` that
/// `counted` accepts hold, for the report's examined counts.
pub fn attachments_examined(
    records: &[Record],
    live: &[PathBuf],
    counted: impl Fn(&Path) -> bool,
) -> usize {
    let none = |_: &str| std::rc::Rc::new(crate::locator::FileText::Missing);
    folder_records(records, &HashMap::new(), live, &none)
        .iter()
        .filter(|r| counted(&r.record.path))
        .map(|r| r.attachments.len())
        .sum()
}

/// Every whitespace-separated token of `text` that could be a relative path,
/// with surrounding markup and punctuation trimmed: the forms a body names an
/// attachment by outside a link (`scripts/run.py`, `` `examples/` ``).
fn path_tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || "`()[]<>\"',;|*".contains(c))
        .map(|t| t.trim_end_matches(['.', ':', '!', '?']))
        .map(|t| t.split('#').next().unwrap_or(""))
        .filter(|t| !t.is_empty() && !t.contains("://") && !t.starts_with(['/', '$', '~']))
}

/// The targets of the inline markdown links in `text` (`[text](target)`,
/// `![alt](target)`), outside fenced code blocks and inline code spans, with
/// any title, `#fragment` and `?query` removed. A target with a scheme
/// (`https:`, `mailto:`), an absolute path or only a fragment is left out:
/// it names nothing in the folder.
pub(crate) fn markdown_link_targets(text: &str) -> Vec<String> {
    markdown_link_targets_at(text)
        .into_iter()
        .map(|(_, target)| target)
        .collect()
}

/// [`markdown_link_targets`] with the 1-indexed line each target is on.
pub(super) fn markdown_link_targets_at(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let trimmed = line.trim_start_matches(' ');
        let marker = trimmed
            .chars()
            .next()
            .filter(|c| (*c == '`' || *c == '~') && line.len() - trimmed.len() <= 3);
        if let Some(m) = marker {
            let run = trimmed.chars().take_while(|c| *c == m).count();
            if run >= 3 {
                match fence {
                    None => {
                        fence = Some((m, run));
                        continue;
                    }
                    Some((open, len))
                        if open == m && run >= len && trimmed[run..].trim().is_empty() =>
                    {
                        fence = None;
                        continue;
                    }
                    Some(_) => {}
                }
            }
        }
        if fence.is_some() {
            continue;
        }
        if let Some(raw) = reference_definition(line) {
            out.extend(link_target(raw).map(|t| (number, t)));
            continue;
        }
        let masked = mask_inline_code(line);
        let mut rest = masked.as_str();
        while let Some(at) = rest.find("](") {
            rest = &rest[at + 2..];
            match inline_destination(rest) {
                Inline::Link(raw, after) => {
                    rest = after;
                    out.extend(link_target(raw).map(|t| (number, t)));
                }
                Inline::NotLink => {}
                Inline::Unclosed => break,
            }
        }
    }
    out
}

/// The destination of a link definition line (`[label]: target "title"`),
/// indented at most three spaces.
fn reference_definition(line: &str) -> Option<&str> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let label = trimmed.strip_prefix('[')?;
    let mut escaped = false;
    let label_end = label.char_indices().find_map(|(i, c)| match c {
        _ if escaped => {
            escaped = false;
            None
        }
        '\\' => {
            escaped = true;
            None
        }
        ']' => Some(i),
        _ => None,
    })?;
    // `[^n]: prose` is a footnote, not a link definition.
    if label_end == 0 || label.starts_with('^') {
        return None;
    }
    let rest = label[label_end + 1..].strip_prefix(':')?.trim_start();
    Some(match rest.strip_prefix('<') {
        Some(r) => r.split_once('>').map_or(r, |(t, _)| t),
        None => rest.split_whitespace().next().unwrap_or(""),
    })
}

/// An inline link's destination, once its `](` is passed.
enum Inline<'t> {
    /// The destination and the text after the link's closing `)`.
    Link(&'t str, &'t str),
    /// Not a link, as CommonMark reads it: scanning goes on after the `](`.
    NotLink,
    /// The line ends inside the link.
    Unclosed,
}

/// The destination of an inline link whose `](` was just passed: `<...>`, or
/// a run without whitespace whose parentheses balance, then an optional
/// quoted or parenthesised title and the closing `)`, as in CommonMark.
fn inline_destination(rest: &str) -> Inline<'_> {
    let body = rest.trim_start();
    let (dest, tail) = if let Some(r) = body.strip_prefix('<') {
        match r.split_once('>') {
            Some(split) => split,
            None => return Inline::NotLink,
        }
    } else {
        let mut depth = 0usize;
        let mut end = None;
        let mut escaped = false;
        for (i, c) in body.char_indices() {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '(' => depth += 1,
                ')' if depth == 0 => {
                    end = Some(i);
                    break;
                }
                ')' => depth -= 1,
                c if c.is_whitespace() => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        match end {
            Some(_) if depth > 0 => return Inline::NotLink,
            Some(at) => (&body[..at], &body[at..]),
            None => return Inline::Unclosed,
        }
    };
    let tail = tail.trim_start();
    let after_title = match tail.chars().next() {
        Some(q @ ('"' | '\'')) => tail[1..].find(q).map(|at| &tail[at + 2..]),
        Some('(') => tail[1..].find(')').map(|at| &tail[at + 2..]),
        Some(_) => Some(tail),
        None => return Inline::Unclosed,
    };
    match after_title
        .map(str::trim_start)
        .and_then(|t| t.strip_prefix(')'))
    {
        Some(after) => Inline::Link(dest, after),
        None => Inline::NotLink,
    }
}

/// A link destination as a folder-relative path, or `None` for one that names
/// nothing in the folder.
fn link_target(raw: &str) -> Option<String> {
    let raw = unescape(raw);
    let target = raw.split(['#', '?']).next().unwrap_or("");
    let has_scheme = target
        .split_once(':')
        .is_some_and(|(scheme, _)| !scheme.is_empty() && !scheme.contains('/'));
    // A `$` target is a path template, resolved by whatever reads it.
    if target.is_empty() || has_scheme || target.starts_with(['/', '$']) {
        return None;
    }
    Some(percent_decode(target))
}

/// `raw` with each backslash-escaped ASCII punctuation character unescaped.
fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(next) if c == '\\' && next.is_ascii_punctuation() => {
                out.push(*next);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

fn percent_decode(target: &str) -> String {
    let bytes = target.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| target.to_string())
}

/// `line` with each inline code span replaced by spaces.
fn mask_inline_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
            in_code = !in_code;
            out.push(' ');
        } else if in_code {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// `target` resolved against the folder `base`, with `.` and `..` folded;
/// `None` when it climbs above the repository root.
fn resolve_relative(base: &Path, target: &str) -> Option<PathBuf> {
    let mut parts: Vec<std::ffi::OsString> = base
        .components()
        .map(|c| c.as_os_str().to_owned())
        .collect();
    for component in Path::new(target).components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                parts.pop()?;
            }
            std::path::Component::Normal(part) => parts.push(part.to_owned()),
            _ => return None,
        }
    }
    Some(parts.iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_targets_skip_code_urls_anchors_and_titles() {
        let text = "See [a](scripts/a.py \"title\") and ![img](img/x.png#frag).\n\
                    `[no](inline.md)` [web](https://x.y/z) [top](#top) [abs](/etc/p)\n\
                    ```\n[fenced](f.md)\n```\n[up](../other.md) [angle](<my file.md>)\n";
        assert_eq!(
            markdown_link_targets(text),
            ["scripts/a.py", "img/x.png", "../other.md", "my file.md"]
        );
    }

    #[test]
    fn link_targets_decode_percent_escapes_balance_parentheses_and_read_definitions() {
        let text = "[x](my%28file%29.md) [y](scripts/a(1).py \"t\") [z](caf%C3%A9.md)\n\
                    [r1]: scripts/missing.py\n   [r2]: <docs/a b.md> \"title\"\n\
                    [r3]: https://x.y/z\n[^1]: A footnote.\n    [code]: indented.md\n\
                    ```\n[r4]: fenced.md\n```\n";
        assert_eq!(
            markdown_link_targets(text),
            [
                "my(file).md",
                "scripts/a(1).py",
                "café.md",
                "scripts/missing.py",
                "docs/a b.md"
            ]
        );
    }

    #[test]
    fn a_label_ends_at_its_first_bracket_escapes_unescape_and_a_non_link_is_skipped() {
        assert_eq!(
            markdown_link_targets("[Docs](docs.md) and [see]: stray\n"),
            ["docs.md"]
        );
        assert_eq!(markdown_link_targets("[a](a\\(b.md)\n"), ["a(b.md"]);
        assert_eq!(
            markdown_link_targets("[a](un(bal.md) then [b](ok.md)\n"),
            ["ok.md"]
        );
        assert_eq!(
            markdown_link_targets("[a](open(x.md [b](ok.md \"t\") [c](<c d.md> 'e')\n"),
            ["ok.md", "c d.md"]
        );
    }

    #[test]
    fn a_relative_target_resolves_against_its_folder() {
        let base = Path::new("docs/sk/pdf");
        assert_eq!(
            resolve_relative(base, "./scripts/../ref.md"),
            Some(PathBuf::from("docs/sk/pdf/ref.md"))
        );
        assert_eq!(resolve_relative(Path::new("a"), "../../x"), None);
    }
}
