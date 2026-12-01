---
Stable-Id: 01M8STRZDR99R3YF6B96FJZE8B
Status: Planned
Phase: '1'
Track: accountability-identity
Blocked-on: —
Implements: ADR-109
Depends-on: MILE-390
---
# 391 — urzua reports which decider group a gated move needs, through garita's adapter

## What

A gated status move produces a finding that names the decider group it needs (group id and the logins the base revision's `authority` table resolves for it), and garita's urzua adapter reads that finding from `urzua check` JSON.

## Why

Under the approved plan garita decides whether the right people approved; urzua only says who must. garita's RFC-13 judge query needs this finding in a stable shape.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- `urzua check --base` on a planted gated move reports the finding with rule, record, field, from and to status, gate, group id and logins, and the logins come from the base revision, not the head.
- The finding's JSON shape is documented in `docs/reference/` and covered by a test that fails if a field is dropped.
- garita's urzua adapter consumes the finding on urzua's own corpus.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
