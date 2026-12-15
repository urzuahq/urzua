---
Stable-Id: 01M8STS1R84JS7PR0DP4GG4JSK
Status: Planned
Phase: '2'
Track: accountability-identity
Blocked-on: garita's GitHub approvals reader is not built yet
Implements: ADR-109
Depends-on: MILE-391
Priority: P3
---
# 393 — urzua stops judging approvers once garita reads GitHub's approvals

## What

`diff.decider-required` stops deciding whether a pull request's approvers satisfy a gate; it reports the needs-group finding and garita reads GitHub's approvals to settle it.

## Why

Two readers of the same approvals can disagree. The plan makes garita the one reader, so urzua's approver check goes once garita's reader has landed.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- `urzua check --base` no longer reads `--actors` approvers to pass or fail a gated move, and a test shows the same move reported as needing its group whatever the approvers and the pull request's author are (`pr-author` evidence is dropped with the approvers).
- `authority.evidence` and the gate action's `actors.sh` are removed, and `urzua check --actors` is refused with a message naming garita.
- This repository's records-gate workflow takes its approval verdict from a garita step, and `diff.decider-required` no longer appears in that workflow's pass/fail logic.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; blocked externally, and a cross-repo migration rather than the adopter's linter. | **structural** |
