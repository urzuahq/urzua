---
Stable-Id: 01M98BQJQMZQ94BBQXPYG4GJQH
Status: Planned
Phase: '1'
Track: code-health
Blocked-on: —
---
# 400 — The stdin-path benchmark step in CI becomes required after its informational week

## What

The CI step that runs `scripts/bench-stdin-path.py` (MILE-398) drops `continue-on-error`, so a pull request whose `check --stdin-path` p95 exceeds 1.5 s fails CI. The step starts informational and turns required after a week of runs on GitHub's runners.

## Why

The maintainer chose, in decision 1060 on 2026-12-02: "waive item 3 for .git/urzua (security), and apply the CI step as informational first (continue-on-error) for a week, then make it required". GitHub's runners are slower than the machine the 1.5 s budget was measured on (0.77 s work tree, 0.89 s with `--at`), so a week of informational runs shows whether the budget holds there before it can block a merge.

## Done means

- The benchmark step in the CI workflow has no `continue-on-error`, and a pull request whose p95 exceeds 1.5 s fails that step.
- The pull request that makes it required cites the informational week's p95 values for both modes, read from the CI logs of at least five runs, each within 1.5 s.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`. **Why:** the maintainer's decision 1060 (quoted above) asks for the step to become required after a week; filed so the second half is tracked, not built. | **structural** |
> | 2026-12-08 | `Blocked-on` cleared: `MILE-398` is Done and the informational step runs from #736 (merged 5fdfe68). First CI reading, on #736's own run (47917391408) on GitHub's runner: p95 1.285 s in the work tree and 1.525 s under `--at HEAD`, the second over the 1.5 s budget, so the week's runs decide whether the budget holds before this item's second criterion can be met. **Why:** the step this milestone waited on has shipped. | **structural** |
