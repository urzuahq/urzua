---
Stable-Id: 01M9H2B3GFQVQ167HDYQHQ27Y6
Status: Planned
Phase: '1'
Track: accountability-identity
Implements:
Blocked-on:
Priority: P2
---
# 420 — A configuration setting lets fix --conflicts pin a hand-edited file git merged cleanly

## What

A setting in `.urzua/config.yaml` that lets an adopter have `urzua fix --conflicts` pin a pinned file git merged
without a conflict and a person then edited during the merge, from the file as edited, with a merge row that says
so. Without the setting the command keeps the narrow reading `MILE-342` built: only a file git itself could not
merge is pinned as merged by hand.

## Why

`MILE-342` pins a hand-merged file only when git itself left it conflicted, and still refuses a hand edit to a file
git merged cleanly, narrower than its item 6's text. The maintainer kept that reading and named this relaxation:
"keep the narrow reading, but then they can relax it with the config maybe" (relayed by the central session,
2026-12-10). An adopter whose merges routinely need a follow-up edit (a union merge driver, a generated file) would
otherwise re-pin each such record by hand.

## Done means

- With the setting on, `fix --conflicts --apply` resolves a record whose pinned file git merged cleanly and that was then edited and staged, pinning the edited file and writing a merge row that says the file was edited by hand after git's merge; shown by a test.
- With the setting absent or off, the same case is refused exactly as `MILE-342` refuses it; shown by a test.
- `SPEC-8` documents the setting, and `ADR-67` carries the decision that adopts it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-10 | Initial record, `Status: Planned`. **Why:** the maintainer's decision on `MILE-342`'s narrowing, "keep the narrow reading, but then they can relax it with the config maybe" (relayed by the central session, 2026-12-10). | **structural** |
