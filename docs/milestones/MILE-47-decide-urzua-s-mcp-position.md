---
Status: Done
Stable-Id: 01M1YN858DBHWE5XJ2JFEVY1F6
Phase: '2'
Track: escalation
Kind: decision
Blocked-on: —
---
# 47 — Decide Urzua's MCP position

## What

Write an RFC deciding Urzua's MCP position: whether to ship an MCP server at all, and if so, why read-only (exposing rejected/superseded decisions so an agent doesn't re-propose what was already tried) rather than write-capable.

## Why

MILE-29 already names "a read-only MCP server" as a build target, but no RFC or ADR backs that stance -- unlike every other build-track milestone, its own `Implements` field is empty. The position (why read-only, why this specific data) needs deciding before the build, not assumed by the milestone's own title.

## Done means

- An RFC states urzua's MCP position: whether to ship an MCP server, why read-only if so, and which data it exposes (rejected and superseded decisions). — waived: superseded-by-decision (ADR-99) -- maintainer decision of 2026-11-13: ADR-99 decides the MCP position without a separate RFC; ADR-99 states the position (ship a read-only server, the data it exposes, the rejected alternatives) and was moved to Accepted in #499
- The RFC is filed under `docs/rfc/` and passes `urzua check`. — waived: superseded-by-decision (ADR-99) -- maintainer decision of 2026-11-13: the position is filed as ADR-99 under `docs/adr/` (Accepted in #499), which `urzua check` covers in CI (`.github/workflows/checks.yml`), and no RFC is filed
- `MILE-29` cites it in `Implements`, so the build milestone no longer rests on an unrecorded stance. — evidence: code:docs/milestones/MILE-29-a-read-only-mcp-server.md@sha256:48c7e02e17e8595dcb75c25bd50edda75f100b3205fa353838773a4af3240967

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. Derived from this record's What and Why; `Status` unchanged. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-11-07 | `Kind: decision` added. **Why:** maintainer decision of 2026-11-07 (`ADR-96` amendment, milestone kinds): this milestone records a decision, so it is judged against a decided record (an Accepted decision or a Shipped spec) rather than a built tier. Its `Status` is computed from its Done means items by `urzua fix`, not set by hand. | **structural** |
> | 2026-11-13 | Blank line removed after the revision-log header row, so the tool can append rows. **Why:** `urzua reverify` and `fix` refused to append to a log whose table was split by a blank line. | **structural** |
> | 2026-11-13 | Done means reworded from an RFC to a decision record. **Why:** the maintainer decided on 2026-11-13 that `ADR-99` decides the MCP position without a separate RFC, taking the recommendation on each choice; `MILE-29` cites it in `Implements`. | **structural** |
> | 2026-11-13 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 3 items resolved, 1 waived) computes to Implemented` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-11-13 | The "MILE-29 cites it" item now cites `MILE-29`'s file as evidence instead of a waiver, and the "passes `urzua check`" item adds the CI workflow that runs it. **Why:** ADR-96 reserves a waiver for a result no file can evidence, and `MILE-29`'s `Implements: ADR-99` is in a file. | **structural** |
> | 2026-11-14 | Restored Done-means items 1 and 2 to their original text (an RFC states the position; filed under `docs/rfc/`) and waived each as `superseded-by-decision (ADR-99)` instead of rewriting them to "a decision record" and `docs/adr/`. The decision is the maintainer's of 2026-11-13 that ADR-99 decides the MCP position without a separate RFC; ADR-99 was moved to Accepted in #499. Item 3 is unchanged. **Why:** an external review (finding 9.2, 9.7) found the items narrowed in the commit that set `Done`; `ADR-96` makes the item waiver the form for a changed scope, and `ADR-101`'s principle that nothing is `Done` without evidence means a record must not read as delivered on an item rewritten to match the work. The ADR file is no longer cited as evidence of the maintainer's acceptance; the waiver cites the decision and the PR. | **substantive** |
> | 2026-12-28 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: code:docs/milestones/MILE-29-a-read-only-mcp-server.md@sha256:48c7e02e17e8 Reason: MILE-29 has Implements: ADR-99, and ADR-99 is Accepted and decides the MCP position, so the build milestone rests on a recorded decision as the third item says; the field is unchanged since 2026-11-13 **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
