---
Stable-Id: 01M8SVBRRZ9Z3B9DSG7RPDT4TX
Status: Planned
Phase: '2'
Track: harness
Blocked-on: garita's policy and GitHub's rulesets do not yet enforce this repository's protected paths
Implements: ADR-109
Depends-on: MILE-396
Priority: P3
---
# 397 — urzua retires its path gates once garita enforces them

## What

Once garita's policy and GitHub's rulesets enforce the paths, urzua removes path gates from `authority.gates` and the policy half of the `protected-paths` guardrail, and keeps refusing the files the harness keeps for itself. It applies to whichever harness serves this repository at the time, urzua's or agent-harness-kit's after MILE-395.

## Why

ADR-109 moves path policy to garita and says nothing is removed from urzua until garita's policy query exists and GitHub's rulesets enforce the same paths. This is that removal.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- `.urzua/config.yaml` declares no `paths:` entry in `authority.gates`, and `urzua check` reports a config finding if one is declared.
- A planted agent edit to `.github/workflows/` is still refused in the session, by garita's policy through the harness, and a planted edit to `.urzua/harness.lock` is still refused as a file the harness keeps for itself.
- The changelog names the removal and the garita replacement.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request ("File the four harness-plan milestones from 786 (3) yourself") as planned work, not built. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; blocked externally, and a cross-repo migration rather than the adopter's linter. | **structural** |
