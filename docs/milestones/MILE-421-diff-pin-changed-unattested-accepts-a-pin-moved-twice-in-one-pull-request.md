---
Stable-Id: 01M9H6YDCY238C20F4QB2CGF99
Status: Planned
Phase: '1'
Track: embodiment-model
Implements: —
Blocked-on: —
Priority: P2
---
# 421 — diff.pin-changed-unattested accepts a pin moved twice in one pull request

## What

`diff.pin-changed-unattested` accepts a pin that one pull request moves twice with `urzua fix --pin --replace`
(`A` to `B`, then `B` to `C`), when each move has its row, so a second move does not have to rewrite or drop the first
move's row.

## Why

`added_ok` in `rust/crates/urzua-core/src/rules/pin_attestation.rs` accepts a replacement's new side only when the
merge base held its old side (`base_has`). A second move's old side is the first move's new side, which the base never
held, so the pin is reported "added with no row the pinning tools write" though both rows are there. Repro, found
while updating pull request #836 (`MILE-236`) on 2026-12-11: that pull request had already moved `MILE-365`'s pin
`code:docs/specs/SPEC-2-urzua-check.md#L338-L343` to `#L343-L348` (row pushed) after SPEC-2 grew above it. A later
commit in the same pull request added eight more lines above that paragraph, and
`urzua fix --pin --apply --ids <MILE-365> --replace 'code:docs/specs/SPEC-2-urzua-check.md#L343-L348=code:docs/specs/SPEC-2-urzua-check.md#L351-L356' --actor agent --reason "..."`
wrote its row, yet `urzua check docs/ --base origin/main` still reported `diff.pin-changed-unattested` on the
`#L351-L356` pin. The workaround was to keep the line count above the pinned paragraph unchanged, which shapes the
document around the tool.

## Done means

- A pull request that moves one pin twice with `urzua fix --pin --replace`, each move with its row, passes `diff.pin-changed-unattested`, shown by a test.
- A chain whose first old side the base did not hold, or whose hashes do not link, is still reported, shown by a test.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-11 | Filed, `Status: Planned`. **Why:** found while updating pull request #836: a second `--replace` of one pin in the same pull request is reported unattested though each move has its row. | **substantive** |
