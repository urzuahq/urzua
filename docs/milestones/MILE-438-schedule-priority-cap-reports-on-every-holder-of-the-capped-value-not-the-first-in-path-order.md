---
Stable-Id: 01M9XGJ0VVX9GT048BTR1935WB
Status: Planned
Phase: '1'
Track: roadmap
Implements: ADR-82
Priority: P2
Blocked-on:
---
# 438 — schedule.priority-cap reports on every holder of the capped value, not the first in path order

## What

`schedule.priority-cap` reports a value held by more records than its cap on every holder of that value, or on the record in scope, not on the first holder in path order only.

## Why

The finding is placed on `held[0]` in `rules/schedule.rs`. A scoped check or the editor hook judging the record that pushes a value over the cap sees no finding: reported on corpus-ax, `urzua check docs/milestones/MILE-2-second.md` gave none. Path order also puts `MILE-10` before `MILE-2`, so the record named is not the one a person added last.

## Done means

- A record that holds a value over its `max_in` cap gets the `schedule.priority-cap` finding when it is the only record checked, and the finding names the count, the cap and the records, as it does for the full corpus.
- A test plants the over-cap corpus, checks only the record that pushes the value over, and fails on the first-holder placement.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial milestone record, `Status: Planned`. | **structural** |
