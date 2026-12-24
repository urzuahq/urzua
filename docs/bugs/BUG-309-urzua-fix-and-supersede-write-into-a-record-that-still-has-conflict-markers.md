---
Stable-Id: 01MAJ4YJJDP05WYTG0CQC98ATR
Status: Open
Found-in: '`urzua supersede --apply` and `urzua fix --apply --ids` on a record with conflict markers in its revision log'
Realized-by:
Implements:
---
# 309 — urzua fix and supersede write into a record that still has conflict markers

## What was wrong

Both commands write into a record a merge left unmerged, when its header still reads. The revision row lands above the
`<<<<<<<` line, out of date order, and the report says `applied` with no notice. `urzua check` does warn about the
unmerged record.

## Why nothing caught it

The tests of unmerged records cover `check`, and `fix --conflicts` which resolves them, not the commands that write to
a record for another reason.

## References

- `urzua fix --conflicts`: resolves such records first.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Open`. **Why:** found by the independent review of pull request 924. | **structural** |
