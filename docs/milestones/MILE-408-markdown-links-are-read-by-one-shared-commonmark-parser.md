---
Stable-Id: 01M9CZN8BJ3W6GTJMVWNSWKBZQ
Status: Planned
Phase: '1'
Track: section-checks
Implements:
Blocked-on: —
Priority: P2
---
# 408 — Markdown links are read by one shared CommonMark parser

## What

One function reads the Markdown link destinations and reference definitions of a record's text, following CommonMark, and every rule that reads a link uses it.

## Why

Several rules scan for `](` by hand, each its own way: `folder.attachment-missing` (`rules/folder.rs`), the empty-link check in `field_state.rs` (`without_link_targets`), and the anchor test in `rules/citation.rs`. Two review rounds of pull request 769 (2026-12-09) found six link shapes the folder rule read wrongly: percent-encoding, parentheses in a destination, reference definitions, a `]:` later on a line, an escaped parenthesis and an unbalanced destination. Each was fixed in that rule alone, so the others can still read the same shapes differently, and the next shape is found one rule at a time. A tested CommonMark parser is a dependency, which needs a change to a protected `Cargo.toml`.

## Done means

- One function returns the link destinations and reference definitions of a text, and the rules named in Why call it instead of their own scans; a grep of `rust/crates` non-test code for `"]("` outside that function finds none.
- The six link shapes from pull request 769's reviews, plus code spans, fenced code, angle-bracket destinations and link titles, are read as CommonMark reads them, shown by one table-driven test of the shared function.
- This repository's own `urzua check docs/` reports the same findings before and after.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Planned`. **Why:** the second review of pull request 769 (2026-12-09) found the folder rule's link parser still misreading CommonMark shapes, and the same hand-written scan exists in other rules (`AGENTS.md`, the review loop: a repeating shape is fixed in the mechanism). | **structural** |
