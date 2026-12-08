---
Stable-Id: 01M9A3Z0E2XQSE12GZ37VDTYB8
Status: Fixed
Found-in: "Building MILE-366, 2026-12-08: retiring the evidence of MILE-114's waived menu item"
Realized-by: test:rust/crates/urzua-cli/tests/fix_rebaseline_integration.rs#fix_pin_remove_takes_a_waived_items_only_locator_with_its_clause_observed_failing@sha256:1233a5903431cee3db0cffdfc3386a2689e7370e0703deb1503bdc518bea1bf0
---
# 261 — fix --pin --remove refuses a waived item's only locator, and check --base then refuses removing it by hand

## What was wrong

A Done-means item that is waived and whose evidence clause holds one pinned locator could not lose
that locator by any attested route. `urzua fix --pin --apply --remove <locator>` refused it ("is not
one of several evidence entries; remove a record's only locator by hand"), and a removal by hand
was then an error of `diff.pin-changed-unattested` on `check --base` ("was removed with no row"),
since only the pinning tools write the row that accounts for it. Leaving the locator in place
failed `urzua fix --rebaseline` once its symbol was deleted, and replacing it with another locator
made the waived item's evidence resolve (`status.waived-item-stale`). Found when `MILE-366` removed
`init`'s menu, which `MILE-114`'s waived menu item cited.

`fix --pin --remove` now removes a waived item's only locator together with the clause opener
before it, when the clause is on the item's first line: an item with a waiver and no evidence
clause is valid (`ADR-96` section 1, rule 4). An unwaived item's only locator, a final-line
clause and a header field's only locator are still refused.

## Why nothing caught it

The removal tests covered a locator among several, in the header field and in items, and never an
item whose clause held one locator. The refusal was written for the header field, where removing
the only locator empties the field, and applied to item clauses unchanged.

## References

- `rust/crates/urzua-core/src/fix/pin.rs` (`locate_removal`, `apply_remove`) and the clause opener
  read in `rust/crates/urzua-core/src/done_items.rs`.
- `MILE-366`, `MILE-114`, `ADR-96`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Filed and fixed in the pull request that builds `MILE-366`: `fix --pin --remove` removes a waived item's only first-line locator with its clause. | **structural** |
> | 2026-12-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/fix_rebaseline_integration.rs#fix_pin_remove_takes_a_waived_items_only_locator_with_its_clause_observed_failing@sha256:1233a5903431 Reason: the regression test for BUG-261: fix --pin --remove takes a waived item's only locator with its clause, the row accounts for it on check --base, and an unwaived item's only locator is still refused **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-08 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
