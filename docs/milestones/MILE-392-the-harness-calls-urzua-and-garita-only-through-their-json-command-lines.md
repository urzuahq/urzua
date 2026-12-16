---
Stable-Id: 01M8STS0J9Q5Y2JSKDEWQ42CBB
Status: Planned
Phase: '2'
Track: harness
Blocked-on: —
Implements: ADR-109
Depends-on: MILE-390, MILE-391, MILE-431
Priority: P3
---
# 392 — The harness calls urzua and garita only through their JSON command lines

## What

The harness code inside urzua calls the urzua engine and garita only through their JSON command lines (`urzua check --stdin-path`, garita's judge query), never through engine library calls.

## Why

The approved plan moves the harness out of urzua later. A seam that is already a process boundary makes that move a relocation, not a rewrite.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- The harness module imports no engine crate item; a test or lint fails if it does.
- Every harness verdict on urzua's own corpus is the same before and after the change, shown by the harness tests passing unchanged.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; blocked externally, and a cross-repo migration rather than the adopter's linter. | **structural** |
> | 2026-12-15 | `Blocked-on` and `Depends-on` corrected; `Status` unchanged. **Why:** the old line said garita's judge query was not built, but it shipped in garita 0.4.0 (garita's MILE-10) and calls `urzua check --stdin-path` today; this seam is urzua's own and waits on `urzua judge` (`MILE-431`). The extraction plan was approved in decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things." | **structural** |
> | 2026-12-15 | `Blocked-on` cleared; `Status` unchanged. **Why:** `MILE-431` (`urzua judge`) is delivered in the same pull request, so this seam no longer waits on it; `Depends-on` still names it. | **structural** |
