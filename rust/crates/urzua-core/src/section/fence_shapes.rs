//! Every way a fence in a record may be opened, filled and closed, each followed
//! by what a rule reads. What a person means to stand after the block is read,
//! but for the shapes `accepted` names, which `SPEC-2` lists.

use super::Fences;
use std::fmt::Write as _;

/// The list item that holds the fence.
struct Item {
    lead: &'static str,
    /// The column its text starts at, and the outer item's.
    width: usize,
    outer: usize,
    /// What stands before the marker of the item after it.
    next: &'static str,
}

const fn item(lead: &'static str, width: usize, outer: usize, next: &'static str) -> Item {
    Item {
        lead,
        width,
        outer,
        next,
    }
}

const ITEMS: [Item; 11] = [
    item("", 0, 0, ""),
    item("- a\n", 2, 0, ""),
    item("1. a\n", 3, 0, ""),
    item("-   a\n", 4, 0, ""),
    item("-   a\n", 4, 0, "   "),
    item("-\ta\n", 4, 0, ""),
    item("  - a\n", 4, 0, "  "),
    item("  - a\n", 4, 0, "   "),
    item("- p\n  - a\n", 4, 2, "  "),
    item("1. p\n   - a\n", 5, 3, "   "),
    item("- p\n\t- a\n", 6, 2, "\t"),
];

const INDENTS: [&str; 10] = [
    "", " ", "  ", "   ", "    ", "     ", "      ", "       ", "        ", "\t",
];

fn columns(indent: &str) -> usize {
    indent.replace('\t', "    ").len()
}

#[derive(Clone, Copy)]
enum Close {
    At(&'static str),
    Longer,
    Shorter,
    WithText,
    Missing,
}

struct Shape<'a> {
    item: &'a Item,
    /// The fence opens behind the item's own marker.
    on_marker: bool,
    blank: &'static str,
    marks: &'static str,
    opened: &'a str,
    content: &'a str,
    close: Close,
    /// Another item and a whole block at this many columns follow.
    later: Option<usize>,
}

impl Shape<'_> {
    fn opened_at(&self) -> usize {
        if self.on_marker {
            self.item.width
        } else {
            columns(self.opened)
        }
    }

    fn text(&self, after: &str) -> String {
        let (marks, opened) = (self.marks, " ".repeat(self.opened_at()));
        let mut text = if self.on_marker {
            self.item.lead.replace('a', marks)
        } else {
            format!("{}{}{}{marks}\n", self.item.lead, self.blank, self.opened)
        };
        let _ = writeln!(text, "{}x", self.content);
        let _ = match self.close {
            Close::At(indent) => writeln!(text, "{indent}{marks}"),
            Close::Longer => writeln!(text, "{opened}{marks}{marks}"),
            Close::Shorter => writeln!(text, "{opened}{}", &marks[1..]),
            Close::WithText => writeln!(text, "{opened}{marks} x"),
            Close::Missing => Ok(()),
        };
        if let Some(at) = self.later {
            let (next, at) = (self.item.next, " ".repeat(at));
            let _ = write!(text, "{next}- m\n\n{at}{marks}\n{at}y\n{at}{marks}\n");
        }
        text + after + "\n"
    }

    /// Whether what follows is meant to be outside the block: it was closed, or
    /// the list item that holds it ended.
    fn ends(&self) -> bool {
        let closed = matches!(self.close, Close::At(_) | Close::Longer);
        closed || (self.item.width > 0 && self.opened_at() >= self.item.width)
    }

    /// Whether the block is written as it should be.
    fn is_clean(&self) -> bool {
        let inside = |at: usize| (self.item.width..self.item.width + 4).contains(&at);
        inside(self.opened_at())
            && columns(self.content) >= self.item.width
            && matches!(self.close, Close::At(at) if inside(columns(at)))
    }

    /// Whether what follows may stay unread. `unread_before`: 0.5.6 did not read
    /// it either.
    fn accepted(&self, unread_before: bool) -> bool {
        let in_no_item = self.opened_at() < self.item.width
            && (self.item.outer == 0 || self.opened_at() < self.item.outer);
        let in_no_item = in_no_item || self.item.width == 0;
        let (closed, sample) = match self.close {
            Close::At(indent) => {
                let at = columns(indent);
                (true, at >= self.opened_at() + 4 || (in_no_item && at >= 4))
            }
            Close::Longer => (true, false),
            _ => (false, false),
        };
        let opens_another = matches!(self.close, Close::Shorter | Close::WithText)
            && columns(self.content) < self.item.width;
        let indented_code = self.item.width == 0 && self.opened_at() >= 4;
        sample
            || indented_code
            || opens_another
            || (unread_before && !closed && self.later.is_some())
    }
}

fn for_each_shape(mut check: impl FnMut(&Shape)) {
    use Close::{At, Longer, Missing, Shorter, WithText};
    let mut closes: Vec<Close> = INDENTS.map(At).to_vec();
    closes.extend([Longer, Shorter, WithText, Missing]);
    let laters: Vec<Option<usize>> = std::iter::once(None).chain((0..6).map(Some)).collect();
    for item in &ITEMS {
        for (blank, on_marker) in [("", false), ("\n", false), ("", true)] {
            for (opened, content) in INDENTS.iter().flat_map(|o| INDENTS.map(|c| (*o, c))) {
                if on_marker && (item.width == 0 || !opened.is_empty()) {
                    continue;
                }
                for (close, later) in closes.iter().flat_map(|c| laters.iter().map(|l| (*c, *l))) {
                    for marks in ["```", "~~~~"] {
                        let shape = Shape {
                            item,
                            on_marker,
                            blank,
                            marks,
                            opened,
                            content,
                            close,
                            later,
                        };
                        let in_item = item.width > 0 && shape.opened_at() >= item.width;
                        let even = on_marker || content == opened;
                        let wanted = later.is_none() || (in_item && even);
                        if wanted && shape.ends() && (marks == "```" || even) {
                            check(&shape);
                        }
                    }
                }
            }
        }
    }
}

/// The lines 0.5.6 read as outside a fence: each reader went by the line alone,
/// the ones of the title and the log at any column.
fn read_before(text: &str, any_column: bool) -> Vec<&str> {
    let mut open: Option<(char, usize)> = None;
    let mut out = Vec::new();
    for line in text.lines() {
        let skipped = |c: char| c == ' ' || (any_column && (c == '>' || c == '\t'));
        let rest = line.trim_start_matches(skipped);
        let near = any_column || line.len() - rest.len() <= 3;
        let run = |c: char| rest.chars().take_while(|x| *x == c).count();
        match (open, rest.chars().next().filter(|c| "`~".contains(*c))) {
            (Some((c, len)), _) if near && run(c) >= len && rest[run(c)..].trim().is_empty() => {
                open = None;
            }
            (None, Some(c)) if near && run(c) >= 3 => open = Some((c, run(c))),
            (None, _) => out.push(line),
            _ => {}
        }
    }
    out
}

fn read_now(mut fences: Fences, text: &str) -> Vec<&str> {
    text.lines().filter(|l| fences.is_prose(l)).collect()
}

#[test]
fn what_stands_after_a_fence_is_read_whatever_way_the_fence_is_indented_and_closed() {
    let (mut shapes, mut wrong) = (0, Vec::new());
    for_each_shape(|shape| {
        let items = format!("{0}- b\n{0}- c", shape.item.next);
        for (what, after) in [
            ("item", items.as_str()),
            ("heading", "## H"),
            ("citation", "\nSee `docs/x.md`."),
            ("title", "# T"),
            ("row", "| 2026 | b | |"),
            ("quoted row", "| 2026 | b | |"),
        ] {
            let mut text = shape.text(after);
            let mut wanted: Vec<String> = after.lines().map(String::from).collect();
            if what == "quoted row" {
                // A tab after a quote mark is two columns wide.
                if text.contains('\t') {
                    continue;
                }
                text = text.lines().map(|l| format!("> {l}\n")).collect();
                wanted = vec![format!("> {after}")];
            }
            wanted.retain(|l| !l.is_empty());
            let log = what.ends_with("row");
            let fences = if log {
                Fences::for_log()
            } else {
                Fences::default()
            };
            let now = read_now(fences, &text);
            let before = read_before(&text, log || what == "title");
            let unread = |lines: &[&str]| !wanted.iter().all(|w| lines.contains(&w.as_str()));
            shapes += 1;
            if unread(&now) && !shape.accepted(unread(&before)) {
                wrong.push(format!("{what} not read: {text:?}"));
            }
            if shape.is_clean() && now.iter().any(|l| l.trim_start_matches(['>', ' ']) == "x") {
                wrong.push(format!("content read: {text:?}"));
            }
        }
    });
    assert!(shapes > 200_000, "{shapes}");
    let some = wrong[..wrong.len().min(20)].join("\n");
    assert!(wrong.is_empty(), "{} of {shapes}:\n{some}", wrong.len());
}
