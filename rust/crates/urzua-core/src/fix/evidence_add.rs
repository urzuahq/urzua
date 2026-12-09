//! `urzua fix --from-commit`: adding locators to a record's evidence field, in
//! the field's own line, before they are pinned.

use crate::line_edit::LineDoc;

/// `content` with the `entries` (`code:path`, `test:path`) added to the
/// frontmatter field `field`: appended to a one-line value, written as the
/// value when it is empty or a lone dash, or added as a new line when the
/// record has no such field. A field that spans lines, a block scalar and a
/// value with a trailing comment are refused with why, since adding to them
/// would rewrite more than the entries.
pub fn add_locators(content: &str, field: &str, entries: &[String]) -> Result<String, String> {
    let mut doc = LineDoc::parse(content);
    let first = doc
        .line(1)
        .map(|l| l.trim_end().trim_start_matches('\u{feff}'));
    if first != Some("---") {
        return Err(format!(
            "the record has no YAML frontmatter to hold the '{field}' field"
        ));
    }
    let closing = (2..)
        .map_while(|n| doc.line(n).map(|l| (n, l)))
        .find(|(_, l)| l.trim_end() == "---")
        .map(|(n, _)| n)
        .ok_or_else(|| "the record's frontmatter is not closed".to_string())?;
    let joined = entries.join(", ");
    let key = format!("{field}:");
    let Some(at) = (2..closing).find(|n| doc.line(*n).is_some_and(|l| l.starts_with(&key))) else {
        doc.insert_after(closing - 1, format!("{field}: '{}'", quote_single(&joined)));
        return Ok(doc.to_string());
    };
    let continues = doc
        .line(at + 1)
        .filter(|_| at + 1 < closing)
        .is_some_and(|l| l.starts_with([' ', '\t']));
    if continues {
        return Err(format!(
            "'{field}' spans several lines; add {joined} to it by hand"
        ));
    }
    let line = doc.line(at).unwrap_or_default().to_string();
    let value = line[key.len()..].trim();
    let edited = match value {
        "" | "—" | "-" | "–" => format!("{field}: '{}'", quote_single(&joined)),
        v if v.starts_with(['>', '|']) => {
            return Err(format!(
                "'{field}' is a block scalar; add {joined} to it by hand"
            ))
        }
        v if v.len() > 1 && v.starts_with('\'') && v.ends_with('\'') => {
            let inner = &v[1..v.len() - 1];
            format!("{field}: '{inner}, {}'", quote_single(&joined))
        }
        v if v.len() > 1 && v.starts_with('"') && v.ends_with('"') => {
            let inner = &v[1..v.len() - 1];
            format!(
                "{field}: \"{inner}, {}\"",
                joined.replace('\\', "\\\\").replace('"', "\\\"")
            )
        }
        v if v.contains(" #") => {
            return Err(format!(
                "'{field}' ends in a comment; add {joined} to it by hand"
            ))
        }
        v => format!("{field}: {v}, {joined}"),
    };
    doc.replace_line(at, edited);
    Ok(doc.to_string())
}

fn quote_single(text: &str) -> String {
    text.replace('\'', "''")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(content: &str) -> Result<String, String> {
        add_locators(
            content,
            "Realized-by",
            &["code:a.rs".into(), "test:t.rs".into()],
        )
    }

    #[test]
    fn appends_to_a_plain_quoted_and_empty_value_and_adds_a_missing_line() {
        assert_eq!(
            add("---\nStatus: X\nRealized-by: code:b.rs\n---\nbody\n").unwrap(),
            "---\nStatus: X\nRealized-by: code:b.rs, code:a.rs, test:t.rs\n---\nbody\n"
        );
        assert_eq!(
            add("---\nRealized-by: 'code:b.rs'\n---\n").unwrap(),
            "---\nRealized-by: 'code:b.rs, code:a.rs, test:t.rs'\n---\n"
        );
        assert_eq!(
            add("---\nRealized-by: —\nStatus: X\n---\n").unwrap(),
            "---\nRealized-by: 'code:a.rs, test:t.rs'\nStatus: X\n---\n"
        );
        assert_eq!(
            add("---\nStatus: X\n---\n").unwrap(),
            "---\nStatus: X\nRealized-by: 'code:a.rs, test:t.rs'\n---\n"
        );
    }

    #[test]
    fn refuses_what_it_would_have_to_rewrite() {
        assert!(add("---\nRealized-by: >-\n  code:b.rs\n---\n")
            .unwrap_err()
            .contains("spans several lines"));
        assert!(add("---\nRealized-by: code:b.rs # why\n---\n")
            .unwrap_err()
            .contains("comment"));
        assert!(add("# no frontmatter\n")
            .unwrap_err()
            .contains("frontmatter"));
    }
}
