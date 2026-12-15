---
Stable-Id: 01M9AC956VDCT68R68CS2RQ324
Status: Planned
Phase: '1'
Track: code-health
Implements:
Blocked-on:
Priority: P2
---
# 407 — check --stdin-path --at HEAD runs within 1.2 s at p95 on CI runners

## What

`urzua check --stdin-path <record> --at HEAD` costs less, so the CI benchmark of `MILE-398`
(`scripts/bench-stdin-path.py`) reports its p95 at or under 1.2 s on GitHub's runners. The budget
stays 1.5 s; the cost comes down, not the bar.

## Why

The CI step of `MILE-398` (informational since #736, per decision 1060) shows `--at HEAD` over its
1.5 s budget on GitHub's runners. In five runs of main on 2026-12-08 its p95 was 1.267, 1.297,
1.536, 1.547 and 1.666 s, against 1.075 to 1.391 s for the work-tree mode of the same runs; each
run's min, median and max sit within about 0.05 s of each other, so the spread is the runner's
speed and `--at` adds a steady 0.23 s. On a development machine the same command takes 0.86 s.
`MILE-400` makes the step required, and at these numbers it would fail about half of CI runs, so it
depends on this milestone. Central's reply of 2026-12-08: "ok: file the milestone to cut --at
HEAD's cost to under 1.2 s on CI and keep MILE-400 blocked; no budget raise."

## Done means

- A profile of `check --stdin-path --at HEAD` on this corpus names where the time beyond the work-tree mode goes, recorded in this milestone's revision log.
- Five consecutive CI runs of the benchmark on main report `--at HEAD` at a p95 of 1.2 s or less, read from their logs and cited by run id in the pull request that closes this milestone.
- The budget in `scripts/bench-stdin-path.py` is still 1.5 s.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Initial record, `Status: Planned`. **Why:** central's reply of 2026-12-08 (quoted under Why) after the CI readings above; filed as planned work, not built. | **structural** |
