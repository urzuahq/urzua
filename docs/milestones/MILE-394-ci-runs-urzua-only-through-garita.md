---
Stable-Id: 01M8STS2ZGK2YWN0ZP2G7905RG
Status: Planned
Phase: '2'
Track: integrations
Blocked-on: garita's judge query and urzua adapter are not built yet
Implements: ADR-109
Depends-on: MILE-391
Priority: P3
---
# 394 — CI runs urzua only through garita

## What

This repository's CI and commit hook run urzua through garita, so one verdict decides a change, instead of calling `urzua check` directly.

## Why

The approved plan has CI, the commit hook and the harness all call garita, so a path rule and a record rule cannot disagree between them.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- The records gate and the commit hook invoke garita, and a planted record violation still fails the gate through garita.
- The records-gate workflow and the pre-commit hook run no `urzua check` except through garita; the editor hook moves with MILE-395, and the pre-push hook and `make ci` keep calling urzua directly as local developer checks.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; blocked externally, and a cross-repo migration rather than the adopter's linter. | **structural** |
