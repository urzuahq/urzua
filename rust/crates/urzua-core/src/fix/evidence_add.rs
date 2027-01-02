//! `urzua fix --from-commit` and `fix --pin --add`: adding locators to a
//! record's evidence, in the field's or the item's own line, before they are
//! pinned.

use super::{HeaderEdit, RecordForm};
use crate::done_items::{DoneItems, ItemsDecl};

/// `content` with the `entries` (`code:path`, `test:path`) added to the header
/// field `field`: appended to a one-line value, written as the value when it is
/// empty or a lone dash, or added as a new line when the record has no such
/// field. What cannot be added to without rewriting more is refused with why.
pub fn add_locators(
    content: &str,
    form: &RecordForm,
    field: &str,
    entries: &[String],
) -> Result<String, String> {
    let mut edit = HeaderEdit::open(content, form);
    edit.append_entries(field, &entries.join(", "))?;
    edit.finish()
}

/// `content` with `entry` added to the evidence clause of Done-means item `n`,
/// or to a clause written for it after the item's one line. What a clause
/// cannot be added to without rewriting the item is refused with why.
pub fn add_to_item(
    content: &str,
    items: &DoneItems,
    decl: &ItemsDecl,
    n: usize,
    entry: &str,
) -> Result<String, String> {
    let item = items.items.iter().find(|i| i.n == n).ok_or_else(|| {
        format!(
            "--item {n}: the '{}' section has {} item(s)",
            decl.section,
            items.items.len()
        )
    })?;
    let by_hand = |why: &str| format!("item {n} {why}; add {entry} to it by hand");
    if item.placeholder {
        return Err(by_hand("is an unfilled placeholder"));
    }
    let mut lines: Vec<String> = content.split_inclusive('\n').map(String::from).collect();
    let at = item.evidence.as_ref().map_or(item.line, |c| c.line);
    let next = lines.get(at).cloned().unwrap_or_default();
    let line = lines
        .get_mut(at - 1)
        .ok_or_else(|| by_hand("is not where it was read"))?;
    match &item.evidence {
        Some(clause) if !clause.valid || clause.text.is_empty() => {
            return Err(by_hand("has an evidence clause that is not all locators"));
        }
        Some(clause) => {
            let end = line
                .rfind(&clause.text)
                .map(|start| start + clause.text.len())
                .ok_or_else(|| by_hand("is not where it was read"))?;
            line.insert_str(end, &format!(", {entry}"));
        }
        None if line.contains(&format!("{}{}", decl.clause_separator, decl.waiver_marker))
            || item.waiver.is_some() =>
        {
            return Err(by_hand("is waived and has no evidence clause"));
        }
        None if next.starts_with([' ', '\t']) && !next.trim().is_empty() => {
            return Err(by_hand("spans several lines and has no evidence clause"));
        }
        None => {
            let end = line.trim_end().len();
            line.insert_str(
                end,
                &format!("{}{} {entry}", decl.clause_separator, decl.evidence_marker),
            );
        }
    }
    Ok(lines.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECL: &str = "{section: Done means, clause_separator: ' — ', evidence_marker: 'evidence:', waiver_marker: 'waived:', partial_status: Planned, waiver_categories: [{name: n}]}";

    fn add_item(body: &str, n: usize) -> Result<String, String> {
        let decl: ItemsDecl = yaml_serde::from_str(DECL).unwrap();
        let items = crate::done_items::parse_items(body, 1, 0, &decl);
        add_to_item(body, &items, &decl, n, "code:a.rs#f")
    }

    #[test]
    fn an_item_gets_the_locator_in_its_clause_or_a_clause_of_its_own() {
        assert_eq!(
            add_item("- One — evidence: test:t.rs\n- Two\n", 1).unwrap(),
            "- One — evidence: test:t.rs, code:a.rs#f\n- Two\n"
        );
        assert_eq!(
            add_item("- One\n- Two\r\n\nProse.\n", 2).unwrap(),
            "- One\n- Two — evidence: code:a.rs#f\r\n\nProse.\n"
        );
        assert_eq!(
            add_item("- One\n  more.\n  evidence: test:t.rs\n", 1).unwrap(),
            "- One\n  more.\n  evidence: test:t.rs, code:a.rs#f\n"
        );
        for (body, n, why) in [
            ("- One\n", 2, "has 1 item(s)"),
            ("- One\n  more.\n", 1, "spans several lines"),
            ("- One — evidence: some prose\n", 1, "not all locators"),
            ("- One — waived: n (2026-01-01): r\n", 1, "waived"),
        ] {
            let error = add_item(body, n).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
    }

    fn add(content: &str) -> Result<String, String> {
        add_locators(
            content,
            &Default::default(),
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
