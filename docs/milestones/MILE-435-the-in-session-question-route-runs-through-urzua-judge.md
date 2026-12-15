---
Stable-Id: 01M9X7EF21921161EMFRSBYJR8
Status: Planned
Phase: '2'
Track: harness
Blocked-on: —
Implements: ADR-109, ADR-105
Depends-on: MILE-431
Priority: P2
---
# 435 — The in-session question route runs through urzua judge

## What

The in-session question that `ADR-105` has the hook put to the person, and the answer it consumes, are produced and read through `urzua judge`, so the kit asks the person without calling `urzua harness`.

## Why

`urzua judge` is read-only and in its first version returns an `ask` verdict with the question's text but does not record an approval, so the route where the host shows no prompt (`ADR-105`) has no process-only path yet. The moved hook must keep that route, or an agent's gated move loses its human gate.

The maintainer, decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."

## Done means

- `urzua judge` returns, for a gated move under `in_session: ask` with no prompt on the host, an `ask` verdict that carries the question exactly as `run/question` renders it, shown by a test that compares the two.
- A second request carrying the person's answer judges the same move as allowed once, and a third identical request asks again, shown by a test of the once-only rule.
- The answer's receipt is written by the same mechanism as before and no agent-writable path records it, shown by a planted agent write that the next judge request ignores.
- The kit's hook asks and consumes the answer through `urzua judge` only, shown by the kit's replay of the `ADR-105` cases.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial record, `Status: Planned`. **Why:** filed from the harness extraction plan of 2026-12-15 (phase 0b), approved in decision 3885 (quoted above); depends on the judge command (`MILE-431`); planned work, not built. | **structural** |
> | 2026-12-15 | Revision row only; `Status`, scope and Done means unchanged. **Why:** a gap left open by `MILE-431` (review of #869, finding 4) for this route to close: on `ask`, `urzua judge`'s `bound` hashes the bytes the query sent, while the editor hook's `ask` approves the file with its receipt row added (`harness_verdict.content`), so a harness that writes the approved content writes bytes `bound` does not cover. `urzua judge` builds no receipt; this route decides which bytes an answer binds. | **structural** |
