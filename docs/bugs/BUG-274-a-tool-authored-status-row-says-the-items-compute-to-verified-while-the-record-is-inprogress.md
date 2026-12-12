---
Stable-Id: 01M9H30ZHQSVKH16K0Q8TWNM39
Status: Open
Found-in: review of PR 816, reading the tool-authored status row on MILE-341
Realized-by:
Implements:
---
# 274 — A tool-authored status row says the items compute to Verified while the record is InProgress

## What was wrong

`urzua fix --apply` writes a status revision row of the form `recomputed Status from 'the Done means items (1 of 4 items resolved) computes to Verified' -- stated Planned disagreed with the computed value InProgress`. The evidence clause says the items compute to `Verified` while the same row sets the record to `InProgress`, so a reader sees two different results for one computation. The clause comes from `evidence: format!("{} computes to {}", judged.evidence, judged.tier)` in `rust/crates/urzua-core/src/fix.rs`, which names the evidence tier, not the status the row is about. The row is on `MILE-341` (2026-12-10, tool-authored).

## Why nothing caught it

No test reads the wording of the status row for a milestone with some, but not all, items resolved. `PR 803` changes the same wording from "computes to" to "evidence tier" for a different bug; whether it also settles this row is not checked.

## References

Open, filed from a review of PR 816 and not fixed there. The fix is in the row's wording, which belongs with `PR 803`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
