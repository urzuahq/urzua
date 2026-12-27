---
Stable-Id: 01M9ZRSPCFWKG4Y8G7EN5M22YB
Status: Open
Found-in: pull request 881, waiving MILE-36's Done item "Each of these is a section an agent reads at session start" after AGENTS.md was cut to 57 lines
Realized-by:
Implements:
---
# 293 — fix --pin cannot remove one item's pin when the same file stays pinned elsewhere in the record

## What was wrong

An `ADR-96` item waiver replaces an item's evidence with `waived:`. When that evidence was a pinned
locator the record also pins elsewhere (MILE-36 pins `code:AGENTS.md` on `Realized-by` and on six
Done items), no tool can drop the waived item's pin with a row:

- `urzua fix --pin --apply --remove 'AGENTS.md'` refuses with "is not one of several evidence
  entries; remove a record's only locator by hand", because each item holds that locator as its
  only entry;
- removing it by hand, as the error says, makes `diff.pin-changed-unattested` (an error) report
  "the pin on 'AGENTS.md' was removed ... un-pinning weakens the evidence", since the base has one
  more pin of that hash than the head and no removal row covers it;
- `--rebaseline` attests the pins that stay, not the one that goes.

So waiving one pinned item of a record, the route `AGENTS.md` prescribes for a scope change, cannot
pass `check` without a waiver record.

## Why nothing caught it

The pin-removal path and the item-waiver path were each tested alone: `--remove` against a locator
that appears once or as one of several entries in a field, and item waivers on items that carried
no pin. No test waives a pinned item whose locator the record keeps pinned elsewhere.

## References

- `rust/crates/urzua-core/src/rules/pin_attestation.rs`, `unattested` and `removed_ok`.
- Pull request 881, where a waiver covered the one finding this produced. The waiver was deleted once that pull request had merged.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-16 | Initial record, `Status: Open`. **Why:** found while waiving a MILE-36 item on pull request 879. | **structural** |
> | 2026-12-16 | Corrected the pull request number in the text above from 879 to 881: pull request 879 merged only the `agent-rules.md` half, and the 57-line `AGENTS.md` landed in pull request 881. The revision rows keep what they said. **Why:** review of pull request 881. | **structural** |
> | 2026-12-27 | The reference to the waiver of pull request 881 no longer names a file. **Why:** that waiver covered one finding of a merged pull request, matches nothing since, and expires on 2026-12-31, when `waiver.matches-nothing` would fail the check. | **structural** |
