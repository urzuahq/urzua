---
Status: Planned
Stable-Id: 01M1Y5JJZAAG3F4D703671BK2C
Phase: '2'
Track: governance-process
Kind: decision
Implements: RFC-9
Depends-on: COND-1
Blocked-on: COND-1 -- RFC-9's own Q2; its Signal says exactly what counts as met.
Priority: P3
---
# 13 — Decide RFC-9: agentic repair tier

## What

An unreliable generator behind a mechanical verifier.

## Why

Explicitly deferred by the project lead: resolve Q2 first.

## Done means

- `RFC-9` question 2 is resolved by the maintainer and recorded.
- The agentic repair tier is then either decided in an ADR (an unreliable generator behind a mechanical verifier, with the verifier's acceptance as the only write path) or rejected with the reason.
- This record's `Blocked-on` is cleared by that decision.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|

> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. Derived from this record's What and Why; `Status` unchanged. | **structural** |
> | 2026-11-05 | `Status` Blocked -> Planned; `Blocked-on` unchanged. **Why:** `Blocked` is derived only (`RFC-48`, `ADR-83`) and this repository no longer writes it as a status. Nothing has started, so the status that matches the progress is `Planned`. What it waits on (RFC-9's own Q2) is a fact or a decision, not a record, so there is no `Depends-on` to state; `Blocked-on` keeps the wait until the `condition` record type exists (`RFC-48`). | **substantive** |
> | 2026-11-05 | `Depends-on: COND-1` added; `Blocked-on` now an explanatory note. `Status` unchanged. **Why:** `MILE-187`: the wait on `RFC-9`'s question 2 was prose, invisible to `urzua roadmap` and the derived `blocked` value; it is now one `Open` condition, COND-1, whose `Signal` states what counts as met. A person moves the condition to `Met`, not this change. | **substantive** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-11-07 | `Kind: decision` added. **Why:** maintainer decision of 2026-11-07 (`ADR-96` amendment, milestone kinds): this milestone records a decision, so it is judged against a decided record (an Accepted decision or a Shipped spec) rather than a built tier. Its `Status` is computed from its Done means items by `urzua fix`, not set by hand. | **structural** |
