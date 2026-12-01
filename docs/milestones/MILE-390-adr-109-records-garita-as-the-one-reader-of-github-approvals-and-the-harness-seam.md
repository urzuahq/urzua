---
Stable-Id: 01M8STRY6CJRNB3HPRV1Z54BCC
Status: Planned
Phase: '1'
Track: governance-process
Blocked-on: —
Implements: ADR-109
---
# 390 — ADR-109 records garita as the one reader of GitHub approvals and the harness seam

## What

ADR-109 says that garita is the one reader of GitHub's computed approvals for content-based needs, that urzua reports which decider group a gated move needs and stops judging who approved it, and that the harness seam is explicit inside urzua until garita's judge query is wired, when the harness moves to agent-harness-kit.

## Why

ADR-109 (Proposed, #695) still describes urzua reading approvals. The org orchestrator's decision log records two answers this ADR does not yet reflect: decision 784 amends 643 so that garita is the one reader of GitHub's computed approvals for content-based needs, and urzua emits 'needs group X' and stops judging approvers; decision 785 (a) keeps the harness in urzua with an explicit seam and moves it to agent-harness-kit once garita's judge query is wired. Both were relayed by the org orchestrator on 2026-12-01 together with the maintainer's approval quoted below.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- ADR-109 states garita as the one approvals reader, the needs-group finding, the seam and the later move, with a revision row quoting the maintainer.
- `urzua check docs/adr/` reports no new finding on ADR-109, and its `Status` is unchanged.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
