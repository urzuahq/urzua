---
Stable-Id: 01M9TS1FNTKTPE1G1BHBBD95T5
Status: Open
Found-in: 'review of the pull request numbered 850 (MILE-426), 2026-12-14'
Realized-by:
Implements:
---
# 281 — A scope change that makes an item opt-in has no sanctioned record form

## What was wrong

AGENTS.md says that when the maintainer changes an item's scope, the item's text stays and the item is
waived with the decision quoted (`ADR-96`). On the pull request numbered 850 the maintainer made the
editor hook's list of rules it could not judge opt-in (`harness.guardrails.editor-hook.output.skipped_rules`,
off by default). MILE-191's Done means item 12 says the allow message names each such rule. Its evidence
test was moved to run with `skipped_rules: true`, so the evidence still resolves.

Waiving item 12 with `superseded-by-decision (ADR-78)` and the maintainer's quote made `urzua check`
report `status.waived-item-stale`: "is waived as superseded-by-decision, and its evidence now resolves:
remove the waiver". The record was finished with a structural revision row carrying the quote instead.
The instruction and the rule disagree whenever a change keeps a behaviour but makes it conditional: one
says waive, the other says the waiver is stale. No single form is sanctioned by both.

Reproduction: on MILE-191 at the head of the pull request numbered 850, append
` — waived: superseded-by-decision (ADR-78) -- <reason>` to item 12 and run `urzua check docs/`.

## Why nothing caught it

`status.waived-item-stale` and the AGENTS.md scope-change rule each assume an item is either delivered as
written or not delivered. Neither covers an item delivered only under a configuration that is no longer
the default, and no test or record exercises that case.

The fix gives the case one path that AGENTS.md and the rule agree on, for example a revision row
quoting the decision as the accepted form, or a waiver clause that names the condition under which the
item holds and is not reported stale.

## References

- MILE-191 item 12 and its 2026-12-14 revision row; the pull request numbered 850.
- `rust/crates/urzua-core/src/rules/delivery_items.rs` (`status.waived-item-stale`).
- AGENTS.md, "A record's Status: who sets it"; `ADR-96`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
