//! `urzua fix --from-commit`: adding locators to a record's evidence field, in
//! the field's own line, before they are pinned.

use super::{HeaderEdit, RecordForm};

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

#[cfg(test)]
mod tests {
    use super::*;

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
