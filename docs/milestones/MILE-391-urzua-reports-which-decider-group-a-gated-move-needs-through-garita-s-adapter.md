---
Stable-Id: 01M8STRZDR99R3YF6B96FJZE8B
Status: Planned
Phase: '2'
Track: accountability-identity
Blocked-on: —
Implements: ADR-109
Depends-on: MILE-390, MILE-399
Priority: P0
Target: 2026-12-18
---
# 391 — urzua reports which decider group a gated move needs, through garita's adapter

## What

A gated status move produces a finding that names the decider group it needs (group id and the logins the base revision's `authority` table resolves for it), and garita's urzua adapter reads that finding from `urzua check` JSON.

## Why

Under the approved plan garita decides whether the right people approved; urzua only says who must. garita's RFC-13 judge query needs this finding in a stable shape.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- `urzua check --base`, and `urzua check --stdin-path` for a proposed edit, on a planted gated move each report the finding with rule, record, field, from and to status, gate, group id and logins, and the logins come from the base revision under `--base`, and from the commit given to `--stdin-path` (MILE-399), never from the proposed content.
- The finding's JSON shape is documented in `docs/reference/` and covered by a test that fails if a field is dropped.
- A CI step in this repository runs garita's judge on a planted gated move and its log shows the needs-group finding taken from urzua's report.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; blocked externally, and a cross-repo migration rather than the adopter's linter. | **structural** |
