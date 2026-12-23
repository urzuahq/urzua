---
Stable-Id: 01M9H97CCHF6QJA4KQZP15GN89
Status: Planned
Phase: '1'
Track: schema-governance
Implements: ADR-96
Blocked-on:
Priority: P1
Target: 2026-12-29
---
# 422 — A milestone delivered and later superseded by a decision has a check-clean status

## What

A way for a milestone whose work was delivered and then superseded by a later decision to reach a `Status` that
`urzua check` accepts and that says so. Today it has none. Two options to weigh: allow `Done` to `WontDo` when every
waiver on the milestone is `superseded-by-decision`, or a terminal `Superseded` status for milestones. Pick one in an
ADR, then build it.

## Why

`ADR-96` computes a milestone's status from its Done means items. When a later decision (`ADR-79`) supersedes the
work, every item is waived `superseded-by-decision`, and a milestone whose items are all waived computes `Not
started`. The stated `Done` then disagrees with the computed state and `urzua fix` cannot move it. Moving it to
`WontDo` by hand is refused by `status.transition-allowed`, because `Done` has no edge to `WontDo`. Review of
PR #835 (`MILE-227`, removal of `urzua audit`) found this on `MILE-62`: its items 1 to 5 describe a command that no
longer exists, and no `Status` it can hold is check-clean. The decision on `MILE-62` is the maintainer's, so that
record is left as pushed until this milestone says what a superseded milestone is.

## Done means

- An ADR decides between allowing `Done` to `WontDo` when every waiver is `superseded-by-decision` and a terminal `Superseded` status for milestones, and states why.
- A milestone delivered and later superseded by a decision, with every item waived `superseded-by-decision`, reaches the decided status through `urzua fix` or a permitted edit, and `urzua check` reports no blocking finding on it; shown by a test.
- A milestone with an unmet item, or a waiver of another reason, is still refused the same move; shown by a test.
- `SPEC-6` documents the status and the transition, and this repository's own corpus carries one such milestone that `urzua check` accepts.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-11 | Initial record, `Status: Planned`. **Why:** review of PR #835 (`MILE-227`) found that a milestone delivered and then superseded by `ADR-79` has no check-clean status. | **structural** |
> | 2026-12-22 | Built the engine half in this PR: `statuses.delivery.items.superseded`, its load errors, the `fix` move, the unwaivable `check` error, `SPEC-3` and `SPEC-6`, and tests for the move, each refusal and a dependent that is not blocked. Left `Planned` and no `Realized-by`: it needs `ADR-117` accepted and the maintainer to apply the `.urzua/config.yaml` change, and this repository has no milestone whose every item was superseded, so its last two Done means items are not met. **Why:** the maintainer's decision 4618 (2026-12-22): "Yes, we should add superseded. It absolutely needs to be in there. We need to be able to supersede decisions. I approve that. I ask for it." | **structural** |
