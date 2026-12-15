---
Stable-Id: 01M9X7EDRTQ1YP7K9JW3C8XVC3
Status: Planned
Phase: '2'
Track: harness
Blocked-on: —
Implements: ADR-109, MILE-395
Depends-on: MILE-433
Priority: P2
---
# 434 — urzua harness is deprecated, then a one-release tombstone points at agent-harness-kit

## What

A deprecation release (about 2027-01-07) tells adopters `urzua harness` moves to the kit, `agent-harness-kit install` migrates them by urzua's existing ownership rule, and a hidden tombstone for one minor release answers `urzua harness ...` with a valid hook output saying it moved, before the commands are removed in 0.6.

## Why

A hook that stops answering fails open or closed depending on the host, so removal needs a release in which the old entries still produce a valid, explanatory output. The plan sets removal in 0.5.0 (`MILE-395`, about 2027-01-14), at least 7 days and 2 releases after the deprecation. The maintainer's answer on 2026-12-15, relayed by central: yes to a tombstone for one minor release, saying "moved, run agent-harness-kit install".

The maintainer, decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."

## Done means

- In the deprecation release `urzua harness` session-start adds the line "`urzua harness` is deprecated; run `agent-harness-kit install`", and the other subcommands warn with a `next_action`; edit output is unchanged, shown by a binary test comparing it to the previous release's.
- `agent-harness-kit install` replaces hook entries that match the lock hash, reports edited entries without guessing, rewrites unchanged command files, and keeps `.urzua/harness.lock` at its path with `schema: 2`; a test covers each of the four.
- In 0.5.0 `urzua harness ...` is hidden and returns a valid hook output saying the harness moved and giving the migrate command, shown by a test; in 0.6 the tombstone is removed.
- `urzua doctor` reports a leftover hook entry that still calls `urzua harness`.
- The changelog of 0.5.0 names `agent-harness-kit` as the replacement.
- `ADR-89`, `SPEC-24`, `SPEC-19` and `SPEC-3` are amended for the move, each with a revision row.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial record, `Status: Planned`. **Why:** filed from the harness extraction plan of 2026-12-15 (phase 0b), approved in decision 3885 (quoted above); parity (`MILE-433`) comes first; planned work, not built. | **structural** |
