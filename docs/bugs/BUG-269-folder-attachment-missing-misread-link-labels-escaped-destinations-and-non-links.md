---
Stable-Id: 01M9D0CBXPTPEQX4YZFV5NE2RE
Status: Fixed
Found-in: review of pull request 769 at 10cbd550 on 2026-12-09
Realized-by: test:rust/crates/urzua-core/src/rules/folder.rs#a_label_ends_at_its_first_bracket_escapes_unescape_and_a_non_link_is_skipped@sha256:04dcffa11005f74bcf5a5b5c89d7c485747c9b5d9bb838379630d452d4decc71
Implements:
---
# 269 — folder.attachment-missing misread link labels, escaped destinations and non-links

## What was wrong

`folder.attachment-missing` read markdown links in a folder record's files with a hand-written parser that
departed from CommonMark in three ways:

- A line starting with `[` and holding `]:` anywhere was taken as a reference definition, so
  `[Docs](docs.md) and [see]: stray` reported `stray` as a missing attachment and never checked `docs.md`.
- A backslash-escaped character kept its backslash: `[a](a\(b.md)` looked for `a\(b.md`, not `a(b.md`.
- A `](` whose destination was unbalanced, or was followed by text other than a title and `)`, was still
  taken as a link: `[a](un(bal.md) then [b](ok.md)` reported `un(bal.md)` and never reached `ok.md`.

## Why nothing caught it

The parser's tests covered only well-formed links. Each case above is a link a reader writes rarely, and the
real corpus the rule was checked against held none of them, so the corpus run found nothing.

## References

Fixed in pull request 769 (`MILE-380`). The test `folder.rs#a_label_ends_at_its_first_bracket_escapes_unescape_and_a_non_link_is_skipped`
was seen failing on each case before its fix.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Open`. **Why:** found in review of pull request 769 and reproduced in a unit test. | **structural** |
> | 2026-12-09 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-core/src/rules/folder.rs#a_label_ends_at_its_first_bracket_escapes_unescape_and_a_non_link_is_skipped@sha256:04dcffa11005 Reason: the test asserts each of the three misread cases parses as CommonMark does, and was seen failing on each before its fix **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-09 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
