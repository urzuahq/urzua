---
Stable-Id: 01M8STRY6CJRNB3HPRV1Z54BCC
Status: Done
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

- ADR-109 states garita as the one approvals reader, the needs-group finding, the seam and the later move, with a revision row quoting the maintainer. — evidence: code:docs/adr/ADR-109-urzua-owns-decisions-and-records-and-whether-a-change-honours-them-garita-owns-which-paths-need-a-person-one-harness-enforces-both.md@sha256:b5378ee084bcc7ffe0bb10c9a3af8ccb4b922c733e7843d1cf0fe1e8cd70ba8d
- `urzua check docs/adr/` reports no new finding on ADR-109, and its `Status` is unchanged. — evidence: code:docs/adr/ADR-109-urzua-owns-decisions-and-records-and-whether-a-change-honours-them-garita-owns-which-paths-need-a-person-one-harness-enforces-both.md@sha256:b5378ee084bcc7ffe0bb10c9a3af8ccb4b922c733e7843d1cf0fe1e8cd70ba8d

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
> | 2026-12-02 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 2 items resolved) computes to Implemented` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-02 | Delivered in pull request 708: ADR-109 records decisions 784 and 785 (a). | **structural** |
> | 2026-12-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: docs/adr/ADR-109-urzua-owns-decisions-and-records-and-whether-a-change-honours-them-garita-owns-which-paths-need-a-person-one-harness-enforces-both.md@sha256:b3db999181bf Reason: first pin of ADR-109 as delivered in this pull request; the two Done-means items describe this exact text **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-15 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/adr/ADR-109-urzua-owns-decisions-and-records-and-whether-a-change-honours-them-garita-owns-which-paths-need-a-person-one-harness-enforces-both.md` b3db999181bf -> a060c40ee617. Reason: ADR-109 moves to Accepted (decision 3885): its Status, Accepted-on and one revision row changed; the decision text is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/adr/ADR-109-urzua-owns-decisions-and-records-and-whether-a-change-honours-them-garita-owns-which-paths-need-a-person-one-harness-enforces-both.md` a060c40ee617 -> 008d9f30529b. Reason: Read the diff of ADR-109: a dated amendment section and its revision row are added (the harness judges each protected-path edit in agent-harness-kit, allowing a version-only update and escalating the rest); the Decision text is unchanged. The claim this record evidences, that ADR-109 records garita as the one reader of GitHub approvals and the harness seam, still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/adr/ADR-109-urzua-owns-decisions-and-records-and-whether-a-change-honours-them-garita-owns-which-paths-need-a-person-one-harness-enforces-both.md` 008d9f30529b -> b5378ee084bc. Reason: Read the diff of ADR-109: a second dated amendment section (decision 4282: the judge call is built in urzua's harness now as an optional configured command, the freeze lifted for that feature only) and its revision row are added; the Decision text is unchanged. The claim this record evidences, that ADR-109 records garita as the one reader of GitHub approvals and the harness seam, still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
