---
Stable-Id: 01M9X7EDRTQ1YP7K9JW3C8XVC3
Status: Planned
Phase: '2'
Track: harness
Blocked-on: —
Implements: ADR-109
Depends-on: MILE-433
Priority: P2
---
# 434 — urzua harness is deprecated and agent-harness-kit install migrates its adopters

## What

A deprecation release (about 2027-01-07) tells adopters `urzua harness` moves to the kit, and `agent-harness-kit install` migrates them by urzua's existing ownership rule, so removal in 0.6.0 (`MILE-395`) lands on adopters who have already moved.

## Why

Removal needs a release before it in which adopters are told, with a `next_action`, where the harness went, and a migration that does not guess at hook entries a person edited. Removal is set for 0.6.0 (`MILE-395`, about 2027-01-14), at least 7 days and 2 releases after the deprecation. This milestone finishes before `MILE-395`; the tombstone is `MILE-395`'s and its removal is `MILE-437`.

The maintainer, decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."

## Done means

- In the deprecation release `urzua harness` session-start adds the line "`urzua harness` is deprecated; run `agent-harness-kit install`", and the other subcommands warn with a `next_action`; edit output is unchanged, shown by a binary test comparing it to the previous release's.
- `agent-harness-kit install` replaces hook entries that match the lock hash, reports edited entries without guessing, rewrites unchanged command files, and keeps `.urzua/harness.lock` at its path with `schema: 2`; a test covers each of the four.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial record, `Status: Planned`. **Why:** filed from the harness extraction plan of 2026-12-15 (phase 0b), approved in decision 3885 (quoted above); parity (`MILE-433`) comes first; planned work, not built. | **structural** |
> | 2026-12-15 | Retitled and narrowed; `Status` unchanged. **Why:** the independent review of the phase 0b pull request found a timing loop: `MILE-395` depended on this milestone, whose Done means needed the 0.5.0 tombstone and its 0.6 removal, both after `MILE-395`'s own removal. The tombstone moves to `MILE-395` and its removal to `MILE-437`; the amendments of `ADR-89`, `SPEC-24`, `SPEC-19` and `SPEC-3` move to `MILE-395`; `Implements` is corrected to `ADR-109` (`SPEC-6`: it names the decision realized). | **structural** |
> | 2026-12-23 | The removal this precedes is named 0.6.0, not 0.5.0; `Status` unchanged. **Why:** the release published as 0.5.0 on 2026-12-23 took the minor bump for the removal of `hooks.on_not_run` (`ADR-114`) and still carries `urzua harness`, so the release that removes the harness is the next minor; the order and the one minor release between them are unchanged. | **structural** |
