//! `docs/reference/adopt.md` installs the agent plugin at the release tag of
//! the binary it documents, so the plugin's hooks never come from a default
//! branch the installed binary has not caught up with.

use std::path::Path;

const MARKETPLACE_ADD: &str = "marketplace add urzuahq/urzua";

fn tags_after_marketplace_add(page: &str) -> Vec<String> {
    page.match_indices(MARKETPLACE_ADD)
        .map(|(at, _)| {
            page[at + MARKETPLACE_ADD.len()..]
                .split(|c: char| c.is_whitespace() || c == '`')
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

#[test]
fn the_adopt_page_installs_the_plugin_at_the_release_tag_it_documents() {
    let page = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/reference/adopt.md"),
    )
    .unwrap();
    let refs = tags_after_marketplace_add(&page);
    assert!(
        !refs.is_empty(),
        "adopt.md no longer shows `{MARKETPLACE_ADD}`"
    );
    let want = format!("@v{}", env!("CARGO_PKG_VERSION"));
    for found in &refs {
        assert_eq!(
            found, &want,
            "every `{MARKETPLACE_ADD}` in adopt.md must name the release tag `{want}`, found `{found}`"
        );
    }
}

#[test]
fn a_marketplace_add_with_no_ref_is_reported() {
    let page = "claude plugin marketplace add urzuahq/urzua\nclaude plugin install urzua@urzua\n";
    assert_eq!(tags_after_marketplace_add(page), vec![String::new()]);
    let page = "`/plugin marketplace add urzuahq/urzua@v1.2.3` then";
    assert_eq!(
        tags_after_marketplace_add(page),
        vec!["@v1.2.3".to_string()]
    );
}
