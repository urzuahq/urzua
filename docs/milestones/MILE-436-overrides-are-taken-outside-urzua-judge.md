---
Stable-Id: 01M9X7EGAEWR1JS1VHGH62Z3BS
Status: Planned
Phase: '2'
Track: harness
Blocked-on: —
Implements: ADR-109
Depends-on: MILE-431
Priority: P2
---
# 436 — Overrides are taken outside urzua judge

## What

A named person's override of a blocked edit is taken by a path outside `urzua judge`, so the judge stays read-only while the override log keeps its attribution and review requirement.

## Why

`urzua judge` refuses overrides in v1 so it can stay read-only, but the harness today lets a named human override a block and logs it to `.urzua/override-log.md` for review. The maintainer's answer on 2026-12-15, relayed by central: refusing overrides outside the judge in v1 is fine. The route needs its own record of where the override is written and who reviews it.

The maintainer, decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."

## Done means

- A decision record states where an override is taken and written once the judge cannot take it, and who reviews it.
- An override taken by that path appends a row to `.urzua/override-log.md` and `override.unreviewed` reports it until a person fills `Reviewed-by`, shown by a binary test.
- An agent cannot take an override through the judge or the kit, shown by a planted request that is refused and logs nothing.
- The kit's hook never sets an override itself.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial record, `Status: Planned`. **Why:** filed from the harness extraction plan of 2026-12-15 (phase 0b), approved in decision 3885 (quoted above); depends on the judge command (`MILE-431`); planned work, not built. | **structural** |
