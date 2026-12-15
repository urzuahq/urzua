---
Stable-Id: 01M8SVBQKETZ1PBSRD2KBVFWZH
Status: Planned
Phase: '2'
Track: harness
Blocked-on: garita's path-policy query (garita RFC-12) is not built yet
Implements: ADR-109
Depends-on: MILE-392
Priority: P3
---
# 396 — The harness asks garita's path policy which paths need a person

## What

For an edit to a path, urzua's harness asks garita's path policy whether a person is needed and who, instead of reading the `paths:` entries of `authority.gates` in `.urzua/config.yaml`, which the `protected-paths` guardrail enforces.

## Why

ADR-109 decides that garita owns which paths need a person and that the harness asks garita's policy for a path. Until the harness asks, the same protected paths stay declared twice.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- The harness's verdict for a path edit comes from garita's policy query, and a test with a stub policy shows `allow`, `ask` and `refuse` each reaching the agent unchanged.
- A parity fixture runs every path in this repository's current `authority.gates` `paths:` entries through both urzua's gate and garita's policy and fails on any difference, and it passes before the switch.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request ("File the four harness-plan milestones from 786 (3) yourself") as planned work, not built. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; blocked externally, and a cross-repo migration rather than the adopter's linter. | **structural** |
