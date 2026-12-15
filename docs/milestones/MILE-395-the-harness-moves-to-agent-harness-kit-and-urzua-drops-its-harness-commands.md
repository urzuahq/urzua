---
Stable-Id: 01M8STS44NNEE0YVZ6EQJH6FNG
Status: Planned
Phase: '2'
Track: harness
Blocked-on: garita's judge query is not wired into the harness yet
Implements: ADR-109
Depends-on: MILE-392
Priority: P3
---
# 395 — The harness moves to agent-harness-kit and urzua drops its harness commands

## What

The harness leaves urzua for agent-harness-kit, and urzua removes its `harness` subcommands once the kit serves this repository.

## Why

The plan's end state: one harness that calls garita, not a harness inside one of the tools it judges with.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- This repository's agent hooks run the agent-harness-kit harness, and a planted gated edit is still refused.
- `urzua harness` no longer exists, and the changelog names the replacement.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; blocked externally, and a cross-repo migration rather than the adopter's linter. | **structural** |
