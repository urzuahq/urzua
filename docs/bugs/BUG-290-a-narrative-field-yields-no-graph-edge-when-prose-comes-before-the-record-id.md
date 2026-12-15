---
Stable-Id: 01M9X81V42EKN21Y0HJK2TBF8S
Status: Open
Found-in: docs/milestones/MILE-283-a-change-to-the-hook-settings-during-a-session-is-refused-or-reported.md
Realized-by:
Implements:
---
# 290 — A narrative field yields no graph edge when prose comes before the record ID

## What was wrong

A narrative field such as `Blocked-on` yields a graph edge only when the record ID comes first, followed by a comma. With prose first, the reference is not parsed, so the hold is invisible to `urzua graph`, the roadmap lists the record as ready and `narrative-field.stale` can never fire.

Reproduction, from the review of the phase 0b pull request (the ten milestones held on `MILE-395`): with `Blocked-on: Held on MILE-395; refile in agent-harness-kit and drop here` on `MILE-283`, `urzua graph` printed no edge from `MILE-283` to `MILE-395`. After rewriting the value to `Blocked-on: MILE-395, held: refile in agent-harness-kit and drop here`, the edge appears. `AGENTS.md` says a narrative field tolerates free prose around the reference, so the first value should have produced the edge too.

## Why nothing caught it

No test puts prose before the ID in a narrative field and counts edges, and `pointer.resolution` has nothing to report on a reference it never parsed, so the loss is silent.

## References

Found in the review of the phase 0b pull request. Engine defect, not fixed here; it needs a decision on how much prose a narrative field may carry ahead of its reference.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial record, `Status: Open`. **Why:** found by the independent review of the phase 0b pull request; filed rather than fixed because the fix changes what a narrative field parses. | **structural** |
