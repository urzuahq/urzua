---
Stable-Id: 01M8TR1N17YRPX3E5P36FVWX61
Status: Open
Found-in: "An independent review of pull request 693 (MILE-382 lifecycle model) at e4995e8b, 2026-12-01"
Realized-by:
---
# 252 — The fix-report conformance test passes on a corpus with no status repairs, so it checks nothing

## What was wrong

`lifecycle_fix_report_repairs_conform` in `rust/crates/urzua-cli/tests/lifecycle_conform.rs` runs `urzua fix` over this repository and checks each status repair it reports against the lifecycle model. On a healthy corpus `fix` reports no status repairs (0 of 679 records on main at the time of the review), so the loop over `moves` never runs and `conform_moves` is never called. The test then passes on its `examined > 100` assertion alone. It prints the repair count, so the run is not silent, but a regression in how `fix` repairs a status would pass as long as the corpus needs no repair.

## Why nothing caught it

No fixture forces a repair. The test reads the live corpus, whose healthy state is the normal case, and its only hard assertion is about how many records were examined, not about how many repairs were checked. This is `SPEC-1`'s no-silent-no-op class: a check that ran on nothing is not distinguishable, by its result, from a check that passed.

## References

- `rust/crates/urzua-cli/tests/lifecycle_conform.rs`: `lifecycle_fix_report_repairs_conform`, the loop over `fix["repairs"]` and `assert!(examined > 100, …)`.
- `MILE-382`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** found by an independent review of pull request 693 before it merged, and confirmed against the code; the fix needs a design call, so it is filed rather than fixed in place. | **structural** |
