//! The words `urzua` prints where a caller must put their own, written `<...>`
//! (`next_action_inputs`). Every printed command takes them from here, so an
//! argument that is still one of them is told from ordinary text (`BUG-308`).

/// The `--reason` of a re-pin.
pub const REPIN_REASON: &str = "<what changed in the pinned file>";
/// The `--reason` of a re-pin after a merge resolved by hand.
pub const MERGED_REASON: &str = "<what the hand-merged code changed>";
/// The `--reason` of a renewal.
pub const RENEW_REASON: &str = "<what you checked>";
/// The `--reason` of a supersession.
pub const SUPERSEDE_REASON: &str = "<who asked for it, in their words>";
/// The `--reason` of a first pin.
pub const PIN_REASON: &str = "<why this evidence carries the claim>";
/// The `--reason` of a pin written again through the tool.
pub const ATTEST_REASON: &str = "<why the claim still holds>";
/// A name: `--name`, `--by`, `--type`.
pub const NAME: &str = "<name>";
/// The title of a new record.
pub const TITLE: &str = "<title>";
/// The reason in a usage line, `<REASON>` in the parser's own.
pub const REASON: &str = "<reason>";
/// The words the rule descriptions and the parser's usage lines use.
const IN_TEXT: [&str; 3] = ["<why>", "<you>", "<by>"];

const PRINTED: [&str; 9] = [
    REPIN_REASON,
    MERGED_REASON,
    RENEW_REASON,
    SUPERSEDE_REASON,
    PIN_REASON,
    ATTEST_REASON,
    NAME,
    TITLE,
    REASON,
];

/// Whether `text` is, whole, a placeholder the binary prints.
pub fn is_printed(text: &str) -> bool {
    (PRINTED.iter().chain(&IN_TEXT)).any(|p| p.eq_ignore_ascii_case(text.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies: BUG-308
    #[test]
    fn only_a_whole_placeholder_is_one() {
        for p in PRINTED {
            assert!(is_printed(p) && is_printed(&format!(" {p} ")), "{p}");
            assert!(!is_printed(&format!("{p} and more")), "{p}");
        }
        assert!(is_printed("<REASON>"));
        for text in [
            "<b> is now <i>",
            "a < b > c",
            "Vec<u8>",
            "<the new parser>",
            "",
        ] {
            assert!(!is_printed(text), "{text}");
        }
    }
}
