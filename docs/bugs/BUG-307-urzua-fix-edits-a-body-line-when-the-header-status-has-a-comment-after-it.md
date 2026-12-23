---
Stable-Id: 01MAJ4YCYP5PQMR2EYJYTRV5K9
Status: Open
Found-in: 'urzua 0.5.0, `urzua fix --apply` on a milestone whose evidence computes to `Done`'
Realized-by:
Implements:
---
# 307 — urzua fix edits a body line when the header Status has a comment after it

## What was wrong

With `Status: Planned # c` in the frontmatter and a line `Status: Planned` in the body, `urzua fix --apply` writes
`Status: Done` on the body line, leaves the header at `Planned`, adds a revision row and reports `applied`. The
header line does not match the stated value because of its comment, and the search goes on past the frontmatter.

The record then says one thing in its header and another in its log.

## Why nothing caught it

The tests of the status repair use header values with nothing after them. No step reads the record back after the
write to see that the header holds the new value.

## References

- `rust/crates/urzua-core/src/fix.rs`, `replace_field_value` and its caller: the line search.
- `urzua supersede` refuses the same record, because it reads its result back.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Open`. **Why:** found by the independent review of pull request 924. | **structural** |
