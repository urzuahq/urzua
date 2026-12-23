---
Stable-Id: 01MAFJCDNS9CWBZZVRVF1PYJ98
Status: Open
Found-in: 'the independent review of pull request 914 (2026-12-22)'
Realized-by:
Implements:
---
# 303 — Of two waiver clauses on one Done means item only the first is read, and nothing says so

## What was wrong

A Done means item may carry clauses after its text, one of them a waiver. When an item is written with two
waiver clauses, `urzua` reads the first and ignores the second without a finding. So
`- A. — waived: not-applicable -- x — waived: superseded-by-decision (ADR-9) -- y` is waived
`not-applicable`, and the same two clauses in the other order make it `superseded-by-decision`.

It matters more once a type declares `statuses.delivery.items.superseded`: there the category decides whether
a finished milestone moves to the superseded status, so the order of two clauses decides a status.

## Why nothing caught it

Every test writes one waiver per item, and `status.done-items-shape` checks the clause it read, not whether
there was another.

The fix is for `status.done-items-shape` to report a second waiver clause on one item and name both.

## References

- `rust/crates/urzua-core/src/done_items.rs`: the clause reader.
- `MILE-422`: the status that reads the category.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-22 | Filed `Open`. **Why:** the independent review of pull request 914 found that the order of two waiver clauses decides the result. | **structural** |
