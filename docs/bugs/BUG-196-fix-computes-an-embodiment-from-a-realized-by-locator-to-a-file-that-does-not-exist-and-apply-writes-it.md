---
Stable-Id: 01M7CAZQKGYF9A90V9MZ27KC42
Status: Fixed
Found-in: 'an external review of urzua, item 1.1 (2026-11-14)'
Realized-by: test:rust/crates/urzua-cli/tests/fix_missing_locator_integration.rs@sha256:86dcb2572ebb41493fae04290c0949e874284e848862f7dd7615d9dfbb07c976, code:rust/crates/urzua-core/src/fix.rs@sha256:b00ffb85e318a35c27b619d208a41ffe109e509e7284d7080688519c8d88f27c, code:rust/crates/urzua-core/src/rules/status.rs@sha256:ff8442168df5b276502212d3ed65c1ae2a1030f0b347b78f0e3705ca871db456
---
# 196 — fix computes an Embodiment from a Realized-by locator to a file that does not exist and --apply writes it

## What was wrong

`urzua fix` computed a record's `Embodiment` and delivery `Status` from every `Realized-by` locator, whether or not the file existed. A record stating `Embodiment: Not started` that cited `test:tests/missing.rs` computed to `Verified`, and `fix --apply` wrote it (a milestone cited `code:src/missing.rs` was likewise set to `Done`). `embodiment.locator-exists` reported the missing file, but the claim read as stronger than `Not started` and the repair wrote it into the record with an attested revision row.

## Why nothing caught it

Every `fix` fixture cited files it never created, so the tests only ever exercised the case where the cited file did not matter; nothing asserted that a locator to a missing file is not evidence.

## References

Fixed in `fix`'s Embodiment repair and in the delivery judgement (`status.delivery-agreement`): only locators that pass the test `embodiment.locator-exists` applies (tracked, present, a scope that resolves) count, and a repair that lowers a claim names the locators it did not count. `SPEC-8` documents it. The regression tests are in `fix_missing_locator_integration.rs`, and the acceptance case `fix-does-not-repair-an-embodiment-from-a-locator-to-a-missing-file` tags this bug.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-14 | Filed and fixed in one pass. **Why:** an external review reproduced `fix --apply` writing `Verified` from a locator to a file that did not exist; the fix is in the same pull request. | **substantive** |
> | 2026-12-28 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/fix_missing_locator_integration.rs@sha256:86dcb2572ebb, code:rust/crates/urzua-core/src/fix.rs@sha256:b00ffb85e318, code:rust/crates/urzua-core/src/rules/status.rs@sha256:ff8442168df5 Reason: fix.rs computes Embodiment and status.rs judges delivery from the locators resolving_realized_by keeps, so a missing file is no evidence; later changes to both files leave that alone. The test file covers a missing test file not written as Verified and a missing code file not setting Done, and passes **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
