//! Splits a record body into its `##` sections (RFC-33 layer 1, MILE-98).
//!
//! Plain data for later rules: this module decides nothing about a
//! section's meaning, only where each one starts and ends. It reads no
//! declaration and emits no finding.

/// One section of a record body: a `##` heading and, when the type declares a
/// `depth`, the deeper headings nested under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The heading text: trimmed, with any closing `#` sequence removed.
    /// Empty for a bare `##`.
    pub heading: String,
    /// The heading's level: the number of `#`, so 2 for `##`, 3 for `###`.
    pub level: u8,
    /// The index, in the same list, of the nearest preceding section of a
    /// shallower level that is still open; `None` for a section that sits
    /// under no other (every `##`).
    pub parent: Option<usize>,
    /// 1-based line of the heading line.
    pub line: usize,
    /// 1-based line of the section's last line (inclusive): the line before
    /// the next heading of the same or a shallower level, or the last line of
    /// the body. A section's range includes the sections nested in it.
    pub end_line: usize,
    /// The lines after the heading line through `end_line`, each followed by
    /// `\n`; carriage returns are not included. Nested headings are part of it.
    pub body: String,
}

/// Splits `body` into its `##` sections, in document order. Equivalent to
/// [`parse_sections_to_depth`] at depth 1.
pub fn parse_sections(body: &str, first_line: usize) -> Vec<Section> {
    parse_sections_to_depth(body, first_line, 1)
}

/// Splits `body` into sections, `depth` levels counting from `##`: depth 1
/// reads `##` only, 2 reads `##` and `###`, and so on (`sections.depth`).
/// Sections are listed in document order, a section before those nested in it.
///
/// `first_line` is the 1-based line number of the first line of `body`
/// within its file, so a caller that strips a header region first still gets
/// file-relative numbers. Text before the first heading belongs to no section.
/// Duplicate headings are kept as separate sections; reporting them is a
/// rule's job. Only ATX headings count: a heading inside a fenced code block,
/// an HTML comment (`<!-- ... -->`, on one line or several), or indented four or more spaces, is not one. A heading deeper than `depth`
/// is body text of the sections around it. Lines may end `\n` or `\r\n`.
pub fn parse_sections_to_depth(body: &str, first_line: usize, depth: u8) -> Vec<Section> {
    let deepest = depth.saturating_add(1);
    let mut lines: Vec<&str> = body.split('\n').collect();
    // A trailing newline ends the last line; it does not start another.
    if lines.last() == Some(&"") {
        lines.pop();
    }

    let mut sections: Vec<Section> = Vec::new();
    // Indexes of the sections still open, shallowest first.
    let mut open: Vec<usize> = Vec::new();
    let mut fences = Fences::default();
    let mut in_comment = false;
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let number = first_line + i;
        let mut heading = None;
        if in_comment {
            // Everything up to the closing `-->` is comment text, a `##` line
            // included.
            in_comment = still_in_comment(line, true);
        } else if !fences.is_prose(line) {
        } else if let Some(unclosed) = html_comment_opening(line) {
            in_comment = unclosed;
        } else {
            heading = atx_heading(line).filter(|(level, _)| (2..=deepest).contains(level));
        }
        if let Some((level, _)) = heading {
            open.retain(|&j| sections[j].level < level);
        }
        // The line belongs to every section still open, a heading line to its
        // ancestors only.
        for &j in &open {
            sections[j].end_line = number;
            sections[j].body.push_str(line);
            sections[j].body.push('\n');
        }
        if let Some((level, text)) = heading {
            sections.push(Section {
                heading: text,
                level,
                parent: open.last().copied(),
                line: number,
                end_line: number,
                body: String::new(),
            });
            open.push(sections.len() - 1);
        }
    }
    sections
}

/// `Some(true)` when `line` starts an HTML comment and ends inside one (its last
/// `<!--` is not closed), `Some(false)` when every comment it opens is closed,
/// `None` when it does not start with `<!--`.
fn html_comment_opening(line: &str) -> Option<bool> {
    let rest = indented_at_most_three(line)?.strip_prefix("<!--")?;
    Some(still_in_comment(rest, true))
}

/// Whether a line that begins inside a comment (`inside`) or outside one ends
/// inside one, following each `-->` and `<!--` in turn.
fn still_in_comment(mut rest: &str, mut inside: bool) -> bool {
    loop {
        let marker = if inside { "-->" } else { "<!--" };
        match rest.find(marker) {
            Some(at) => {
                rest = &rest[at + marker.len()..];
                inside = !inside;
            }
            None => return inside,
        }
    }
}

/// Fenced code blocks, read line by line as CommonMark reads them, so every
/// reader of a record's structure skips the same lines. A fence opens on three
/// or more backticks or tildes, and a backtick fence's info string holds no
/// backtick (`` ```urzua check``` runs `` is prose). It closes on a run of the
/// same character at least as long with nothing after it, or where the list item
/// or blockquote that holds it ends.
///
/// A line that opens a fence behind a list marker (`` - ``` ``) is prose, since
/// it is a list item too; the lines after it are not. Fence marks indented as
/// code are skipped with the code under them.
#[derive(Debug, Default)]
pub(crate) struct Fences {
    /// Whether this looks for the record's log, which may sit in a blockquote:
    /// quote marks then hold fences, and fence marks indented as code are
    /// skipped in a paragraph too, so that no sample is taken for the log.
    for_log: bool,
    holders: Vec<Holder>,
    open: Option<Fence>,
    /// A fence whose holder ended before a closing line came, or fence marks
    /// indented as code in a paragraph. The next closing line still closes it:
    /// its content or that line was indented too little. CommonMark opens a
    /// block there, which would hide what follows.
    unclosed: Option<Fence>,
    /// Whether a list item or a heading came after `unclosed`.
    passed: bool,
    in_paragraph: bool,
}

/// What a line can sit in: a blockquote, or a list item whose content starts at
/// this many columns.
#[derive(Debug, Clone, Copy)]
enum Holder {
    Quote,
    Item(usize),
}

/// An open code block: its marker character and run length, and whether it is
/// indented code rather than a fence.
#[derive(Debug, Clone, Copy)]
struct Fence {
    marker: char,
    len: usize,
    indented: bool,
    /// The columns before the opening line's marker, and the quote marks there.
    place: (usize, usize),
    /// Whether it opened four or more columns in, or behind a list marker.
    deep: bool,
}

impl Fences {
    /// The reader for what looks for a record's revision log.
    pub(crate) fn for_log() -> Self {
        Fences {
            for_log: true,
            ..Fences::default()
        }
    }

    /// Whether `line`, read next, is outside every fence and not a fence line.
    pub(crate) fn is_prose(&mut self, line: &str) -> bool {
        let line = expand_tabs(line);
        let (held, mut rest) = self.held(&line);
        let all_held = held == self.holders.len();
        let ended = self.open.take();
        if let Some(open) = ended {
            let holds = !open.indented || indent(rest) >= 4 || rest.trim().is_empty();
            if all_held && holds {
                let in_item = !self.holders.is_empty() && open.is_near(place(&line, rest));
                let may_close = open.indented || indent(rest) < 4 || in_item;
                self.open = (!may_close || !open.is_closed_by(rest)).then_some(open);
                return false;
            }
            self.unclosed = (!open.indented || !self.holders.is_empty()).then_some(open);
            self.passed = false;
        }
        if !all_held && self.in_paragraph && continues_paragraph(rest) {
            return true;
        }
        self.holders.truncate(held);
        let mut in_paragraph = self.in_paragraph && all_held;
        let mut is_item = false;
        while let Some((holder, inner)) = self.holder(rest, in_paragraph) {
            self.holders.push(holder);
            is_item |= matches!(holder, Holder::Item(_));
            in_paragraph = false;
            rest = inner;
        }
        let place = place(&line, rest);
        let closes = |f: Fence| {
            let same_depth = ended.is_some() || f.place.1 == place.1;
            // After another item, marks elsewhere open that item's own block.
            let own_block = f.deep && self.passed && f.place.0 != place.0;
            f.is_near(place) && same_depth && !own_block && f.is_closed_by(rest)
        };
        if !is_item && self.unclosed.is_some_and(closes) {
            self.unclosed = None;
            self.in_paragraph = false;
            return false;
        }
        let looks_like_item = list_marker(rest.trim_start_matches(' '), false).is_some();
        self.passed |= is_item || looks_like_item || atx_heading(rest).is_some();
        if let Some(mut fence) = Fence::opening(rest, place) {
            fence.deep |= is_item;
            let is_text = fence.indented && in_paragraph && !self.for_log;
            self.open = (!is_text).then_some(fence);
            self.unclosed = is_text.then_some(fence);
            self.passed = false;
        }
        self.in_paragraph = self.open.is_none()
            && !rest.trim_matches([' ', '-', '=', '*', '_']).is_empty()
            && atx_heading(rest).is_none()
            && (in_paragraph || indent(rest) < 4);
        self.open.is_none() || is_item
    }

    /// Whether the lines read so far end inside a fence that the next line, if
    /// it is not indented or quoted, is still part of.
    pub(crate) fn is_open(&self) -> bool {
        self.holders.is_empty() && self.open.is_some_and(|f| !f.indented)
    }

    /// How many of the open holders `line` belongs to, and its text inside them.
    /// Code in a fence may be one column short of its item, unless a list marker
    /// starts there: that is the next item, after a fence nobody closed.
    fn held<'a>(&self, line: &'a str) -> (usize, &'a str) {
        let short = |rest: &str| {
            let starts_item = list_marker(rest.trim_start_matches(' '), false).is_some();
            usize::from(self.open.is_some() && !starts_item)
        };
        let mut rest = line;
        for (n, holder) in self.holders.iter().enumerate() {
            rest = match holder {
                Holder::Quote => match unquoted(rest) {
                    Some(inner) => inner,
                    None => return (n, rest),
                },
                Holder::Item(_) if rest.trim().is_empty() => rest,
                Holder::Item(width) if indent(rest) + short(rest) >= *width => {
                    &rest[indent(rest).min(*width)..]
                }
                Holder::Item(_) => return (n, rest),
            };
        }
        (self.holders.len(), rest)
    }

    /// The holder that starts at `rest`, and the text inside it.
    fn holder<'a>(&self, rest: &'a str, in_paragraph: bool) -> Option<(Holder, &'a str)> {
        if let Some(inner) = unquoted(rest).filter(|_| self.for_log) {
            return Some((Holder::Quote, inner));
        }
        let marker = list_marker(rest, in_paragraph)?;
        let after = &rest[marker..];
        let gap = match indent(after) {
            gap @ 1..=4 if gap < after.len() => gap,
            _ => after.len().min(1),
        };
        Some((Holder::Item(marker + gap.max(1)), &after[gap..]))
    }
}

impl Fence {
    fn opening(rest: &str, place: (usize, usize)) -> Option<Fence> {
        let text = fence_text(rest);
        let marker = text.chars().next().filter(|c| *c == '`' || *c == '~')?;
        let len = text.chars().take_while(|c| *c == marker).count();
        if len < 3 || (marker == '`' && text[len..].contains('`')) {
            return None;
        }
        Some(Fence {
            marker,
            len,
            indented: indent(rest) >= 4,
            place,
            deep: place.0 >= 4,
        })
    }

    /// Whether `rest` is a closing line for this fence, wherever it stands.
    fn is_closed_by(self, rest: &str) -> bool {
        let text = fence_text(rest);
        let run = text.chars().take_while(|c| *c == self.marker).count();
        run >= self.len && text[run..].trim().is_empty()
    }

    /// Whether a line at `place` is far enough left to close this fence. Fence
    /// marks four or more columns further in are a sample inside it.
    fn is_near(self, place: (usize, usize)) -> bool {
        place.0 < self.place.0 + 4
    }
}

/// `rest` from its fence marks on, where it has any. In indented code the marks
/// of a sample may be quoted.
fn fence_text(rest: &str) -> &str {
    match indent(rest) {
        0..=3 => rest.trim_start_matches(' '),
        _ => rest.trim_start_matches([' ', '>']),
    }
}

/// `line` with each tab as the spaces to the next multiple of four columns.
fn expand_tabs(line: &str) -> std::borrow::Cow<'_, str> {
    if !line.contains('\t') {
        return line.into();
    }
    let mut out = String::new();
    let mut column = 0;
    for c in line.chars() {
        let width = if c == '\t' { 4 - column % 4 } else { 1 };
        out.extend(std::iter::repeat_n(if c == '\t' { ' ' } else { c }, width));
        column += width;
    }
    out.into()
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// The columns of `line` before the text of `rest`, its end, and the quote marks
/// among them.
fn place(line: &str, rest: &str) -> (usize, usize) {
    let before = &line[..line.len() - rest.trim_start_matches(' ').len()];
    (before.len(), before.matches('>').count())
}

/// `line` inside its first blockquote mark, or `None` when it has none.
fn unquoted(line: &str) -> Option<&str> {
    let inner = indented_at_most_three(line)?.strip_prefix('>')?;
    Some(inner.strip_prefix(' ').unwrap_or(inner))
}

/// The length of the list marker `line` starts with, its indent included. Only
/// a list that starts at 1 can interrupt a paragraph.
fn list_marker(line: &str, in_paragraph: bool) -> Option<usize> {
    let rest = indented_at_most_three(line)?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let mark = rest[digits..].chars().next()?;
    let is_marker = match digits {
        0 => matches!(mark, '-' | '*' | '+'),
        1..=9 => matches!(mark, '.' | ')') && (!in_paragraph || &rest[..digits] == "1"),
        _ => false,
    };
    let after = rest.get(digits + 1..)?;
    (is_marker && (after.is_empty() || after.starts_with(' '))).then_some(indent(line) + digits + 1)
}

/// Whether a line outside the holder of the paragraph before it is still that
/// paragraph's text: it starts no block of its own.
fn continues_paragraph(rest: &str) -> bool {
    let text = rest.trim_start_matches(' ');
    let starts_block = text.starts_with(['#', '>', '<', '|', '`', '~', '-', '*', '_', '='])
        || list_marker(rest, false).is_some();
    !text.is_empty() && !starts_block
}

/// `line` without its leading spaces, or `None` when it has four or more
/// (or a tab), which makes it indented code rather than markup.
fn indented_at_most_three(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(' ');
    (line.len() - rest.len() <= 3 && !rest.starts_with('\t')).then_some(rest)
}

/// The level and text when `line` is an ATX heading (1 to 6 `#`).
fn atx_heading(line: &str) -> Option<(u8, String)> {
    let rest = indented_at_most_three(line)?;
    let hashes = rest.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &rest[hashes..];
    if !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    let text = rest.trim();
    let open = text.trim_end_matches('#');
    // A closing `#` sequence counts only when set off by whitespace.
    let text = if open.is_empty() || open.ends_with([' ', '\t']) {
        open.trim_end()
    } else {
        text
    };
    Some((hashes as u8, text.to_string()))
}

#[cfg(test)]
mod fence_shapes;

#[cfg(test)]
mod tests {
    use super::*;

    fn headings(sections: &[Section]) -> Vec<&str> {
        sections.iter().map(|s| s.heading.as_str()).collect()
    }

    #[test]
    fn a_body_with_no_sections_yields_none() {
        assert!(parse_sections("", 1).is_empty());
        assert!(parse_sections("Just prose.\n\n# Title\n\n### Not h2\n", 1).is_empty());
    }

    #[test]
    fn sections_carry_heading_line_end_line_and_body() {
        let body = "# Title\n\nintro\n\n## Context\nwhy\n\n## Decision\nwhat\nmore\n";
        let s = parse_sections(body, 1);
        assert_eq!(headings(&s), ["Context", "Decision"]);
        assert_eq!((s[0].line, s[0].end_line), (5, 7));
        assert_eq!(s[0].body, "why\n\n");
        assert_eq!((s[1].line, s[1].end_line), (8, 10));
        assert_eq!(s[1].body, "what\nmore\n");
    }

    #[test]
    fn first_line_offsets_every_number() {
        let s = parse_sections("## A\nx\n## B\n", 10);
        assert_eq!((s[0].line, s[0].end_line), (10, 11));
        assert_eq!((s[1].line, s[1].end_line), (12, 12));
    }

    #[test]
    fn a_section_may_be_empty_and_the_last_may_lack_a_trailing_newline() {
        let s = parse_sections("## A\n## B\ntext", 1);
        assert_eq!((s[0].line, s[0].end_line, s[0].body.as_str()), (1, 1, ""));
        assert_eq!(
            (s[1].line, s[1].end_line, s[1].body.as_str()),
            (2, 3, "text\n")
        );
    }

    #[test]
    fn duplicate_headings_stay_separate_sections_in_order() {
        let s = parse_sections("## Notes\na\n## Notes\nb\n", 1);
        assert_eq!(headings(&s), ["Notes", "Notes"]);
        assert_eq!((s[0].line, s[1].line), (1, 3));
    }

    #[test]
    fn a_heading_inside_a_fenced_block_is_not_a_section() {
        let body = "## Real\n```md\n## Fake\n```\n~~~\n## Also fake\n~~~\n## Second\n";
        let s = parse_sections(body, 1);
        assert_eq!(headings(&s), ["Real", "Second"]);
        assert_eq!(s[0].end_line, 7);
    }

    #[test]
    fn a_fence_closes_only_on_its_own_marker_and_at_least_its_length() {
        let body = "````\n```\n## fake\n```\n## still fake\n````\n## Real\n~~~\n## fake\n```\n## fake\n~~~\n## After\n";
        assert_eq!(headings(&parse_sections(body, 1)), ["Real", "After"]);
    }

    #[test]
    fn an_unclosed_fence_swallows_the_rest_of_the_body() {
        let s = parse_sections("## A\n```\n## B\n## C\n", 1);
        assert_eq!(headings(&s), ["A"]);
        assert_eq!(s[0].end_line, 4);
    }

    #[test]
    fn crlf_line_endings_give_the_same_sections() {
        let lf = parse_sections("## A\nx\n\n## B\ny\n", 1);
        let crlf = parse_sections("## A\r\nx\r\n\r\n## B\r\ny\r\n", 1);
        assert_eq!(lf, crlf);
        assert_eq!(crlf[0].heading, "A");
    }

    #[test]
    fn crlf_does_not_hide_a_fence_or_leak_a_carriage_return() {
        let s = parse_sections("## A\r\n```\r\n## Fake\r\n```\r\n## B\r\n", 1);
        assert_eq!(headings(&s), ["A", "B"]);
        assert!(!s[0].body.contains('\r'));
    }

    #[test]
    fn heading_text_is_trimmed_and_closing_hashes_removed() {
        let s = parse_sections("##   Spaced   \n## Closed ##\n## Hash#tag\n##\n", 1);
        assert_eq!(headings(&s), ["Spaced", "Closed", "Hash#tag", ""]);
    }

    #[test]
    fn only_a_true_h2_counts() {
        let body = "##NoSpace\n### H3\n#### H4\n    ## indented code\n   ## Three spaces ok\n";
        assert_eq!(headings(&parse_sections(body, 1)), ["Three spaces ok"]);
    }

    #[test]
    fn deeper_headings_stay_inside_their_h2_body() {
        let s = parse_sections("## A\n### Sub\ntext\n## B\n", 1);
        assert_eq!(s[0].body, "### Sub\ntext\n");
    }

    fn tree(body: &str, depth: u8) -> Vec<(u8, String, Option<usize>, usize, usize)> {
        parse_sections_to_depth(body, 1, depth)
            .into_iter()
            .map(|s| (s.level, s.heading, s.parent, s.line, s.end_line))
            .collect()
    }

    #[test]
    fn depth_one_is_exactly_parse_sections_and_every_section_is_level_two() {
        let body = "## A\n### Sub\ntext\n## B\n";
        assert_eq!(parse_sections_to_depth(body, 1, 1), parse_sections(body, 1));
        assert!(parse_sections(body, 1)
            .iter()
            .all(|s| s.level == 2 && s.parent.is_none()));
    }

    #[test]
    fn depth_two_makes_h3_a_section_nested_under_its_h2() {
        let body = "## A\n### One\nx\n### Two\ny\n## B\n### Three\nz\n";
        assert_eq!(
            tree(body, 2),
            vec![
                (2, "A".into(), None, 1, 5),
                (3, "One".into(), Some(0), 2, 3),
                (3, "Two".into(), Some(0), 4, 5),
                (2, "B".into(), None, 6, 8),
                (3, "Three".into(), Some(3), 7, 8),
            ]
        );
    }

    #[test]
    fn an_h2_body_still_holds_its_subsections_text_at_any_depth() {
        let s = parse_sections_to_depth("## A\n### Sub\ntext\n## B\n", 1, 2);
        assert_eq!(s[0].body, "### Sub\ntext\n");
        assert_eq!(s[1].body, "text\n");
    }

    #[test]
    fn a_deeper_heading_than_depth_allows_is_body_not_a_section() {
        let body = "## A\n### B\n#### C\nx\n";
        assert_eq!(tree(body, 2).len(), 2);
        assert_eq!(tree(body, 3).len(), 3);
        assert_eq!(tree(body, 3)[2], (4, "C".into(), Some(1), 3, 4));
    }

    #[test]
    fn an_h3_before_any_h2_has_no_parent_and_a_skipped_level_attaches_to_the_nearest_shallower() {
        let s = tree("### Lone\n## A\n#### Deep\n", 2);
        assert_eq!(s[0].2, None);
        let s = tree("## A\n#### Deep\n", 2);
        assert_eq!(s.len(), 1, "a #### is beyond depth 2 (levels 2..=3)");
        let s = tree("## A\n#### Deep\n", 3);
        assert_eq!(s[1], (4, "Deep".into(), Some(0), 2, 2));
    }

    fn prose(text: &str) -> Vec<bool> {
        let mut f = Fences::default();
        text.lines().map(|l| f.is_prose(l)).collect()
    }

    #[test]
    fn a_shorter_fence_inside_a_longer_one_does_not_close_it() {
        assert_eq!(
            prose("````\n```\n# x\n````\n# y"),
            [false, false, false, false, true]
        );
    }

    #[test]
    fn a_fence_line_with_an_info_string_does_not_close_a_fence() {
        assert_eq!(
            prose("```\n```rust\n# x\n```\n# y"),
            [false, false, false, false, true]
        );
    }

    #[test]
    fn a_line_that_starts_with_an_inline_span_of_three_backticks_opens_nothing() {
        assert_eq!(prose("```urzua check``` runs it.\nx"), [true, true]);
        assert_eq!(prose("~~~ a `b` ~~~\nx"), [false, false]);
    }

    /// The lines of `text` that are read as prose, blank ones left out.
    fn read(mut fences: Fences, text: &str) -> Vec<&str> {
        text.lines()
            .filter(|l| fences.is_prose(l) && !l.trim().is_empty())
            .collect()
    }

    #[test]
    fn an_indented_fence_ends_with_the_lines_indented_under_it() {
        for indent in ["    ", "\t", " \t"] {
            assert_eq!(
                prose(&format!("{indent}```\n{indent}x\n\n{indent}y\nz")),
                [false, false, false, false, true],
                "{indent:?}"
            );
            assert_eq!(
                prose(&format!("{indent}```\n{indent}x\n{indent}```\n{indent}y")),
                [false, false, false, true],
                "{indent:?}"
            );
        }
        assert_eq!(
            prose("   ```\nx\n    ```\n   ```\ny")[1..],
            [false, false, false, true]
        );
    }

    #[test]
    fn a_fence_ends_with_the_list_item_that_holds_it() {
        for (text, expected) in [
            (
                "  - a\n\n    ```\n    x\n  - b\n  - c",
                vec!["  - a", "  - b", "  - c"],
            ),
            ("- a\n  ```\n  x\n- b", vec!["- a", "- b"]),
            (
                "- a\n  ```\n  x\n- ```\n  ```\n  b",
                vec!["- a", "- ```", "  b"],
            ),
            ("- a\n  ```\n  x\n## H", vec!["- a", "## H"]),
            (
                "1. a\n   - b\n     ```\n     x\n   - c",
                vec!["1. a", "   - b", "   - c"],
            ),
            (
                "- a\nwrapped\n  ```\n  x\n  ```\n- b",
                vec!["- a", "wrapped", "- b"],
            ),
            ("- ```\n  x\n  ```\n- b", vec!["- ```", "- b"]),
            ("- a\n\n\t```\n\tx\n\t```\n- b", vec!["- a", "- b"]),
            ("---\n    ```\n    x\n    ```\ny", vec!["---", "y"]),
        ] {
            assert_eq!(read(Fences::default(), text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_closing_line_after_content_indented_too_little_opens_no_block() {
        let text = "- a\n  ```\nx\n  ```\n- b\n";
        assert_eq!(read(Fences::default(), text), ["- a", "x", "- b"]);
    }

    #[test]
    fn a_quoted_fence_is_read_inside_lists_and_ends_with_its_quote() {
        for (text, expected) in [
            ("> ```\n> x\n> ```\n> y", vec!["> y"]),
            ("- a\n  > ```\n  > x\n  > ```\n- b", vec!["- a", "- b"]),
            ("> - a\n>   ```\n>   x\n> - b", vec!["> - a", "> - b"]),
            ("> > ```\n> > x\n\ny", vec!["y"]),
            ("> ```\n> x\n\n```\ny\n```\nz", vec!["z"]),
            (">- a\n>  ```\n>  x\n> ```\ny", vec![">- a", "y"]),
            (
                "- a\n      ```\n      x\n      ```\n- b",
                vec!["- a", "- b"],
            ),
        ] {
            assert_eq!(read(Fences::for_log(), text), expected, "{text:?}");
        }
        assert_eq!(read(Fences::default(), "> ```\n> x"), ["> ```", "> x"]);
    }

    #[test]
    fn an_h3_inside_a_fence_is_not_a_section() {
        let s = tree("## A\n```\n### Fake\n```\n### Real\n", 2);
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].1, "Real");
    }
}
