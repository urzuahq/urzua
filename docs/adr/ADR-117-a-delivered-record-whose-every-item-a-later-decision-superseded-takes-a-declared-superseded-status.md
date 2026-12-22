---
Stable-Id: 01MAF658QG3SP2KW7EBXKBA84A
Status: Proposed
Date: 2026-12-22
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
---
# 117 — A delivered record whose every item a later decision superseded takes a declared Superseded status

## Context

`ADR-96` computes a milestone's status from its "Done means" items. When a later decision replaces work that
was already delivered, each item is waived `superseded-by-decision`, and a milestone whose items are all
waived computes `Not started`. Its `Done` then disagrees with the computed state, `urzua fix` cannot repair
it, and `status.transition-allowed` refuses `Done` to `WontDo`. So no status passes `urzua check`.

`MILE-62` is that case: `ADR-79` folded `urzua audit` into `check`, and the milestone's items describe a
command that no longer exists. `MILE-422` asks for a decision on what such a milestone is.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. A terminal status, `Superseded`, that a type declares and that the items must prove (chosen) | Says what happened: the work was delivered, then replaced; `check` holds the claim to the items and `fix` can set it; opt-in, so no adopter's records change | One more status, and one more key to declare |
| B. Allow `Done` to `WontDo` when every waiver is `superseded-by-decision` | No new status | `WontDo` says the work was never done, which is false; a reader cannot tell a dropped milestone from a replaced one |

## Decision

In the context of milestones whose status is computed from their items (`ADR-96`), facing a delivered
milestone that no status fits once a later decision replaces its work, the maintainer chose option A
(decision 4426, 2026-12-22): a type may declare a terminal status for a delivered record whose every item is
waived with a named category. The aim is a status that is true and that the tool can check, accepting one
more status and one more key.

- The key is `statuses.delivery.items.superseded`, with `status` (the status, a declared `success` one) and
  `waiver_category` (the category every item must be waived with). The engine names neither value. A type
  that does not declare the key behaves as today.
- `urzua fix --apply` moves a finished record to that status when every item is waived with that category.
- `urzua check` reports an error, which no waiver can silence, on a record that states the status while any
  item is unmet, met by evidence, or waived for another reason, or while it has no items.
- The status is terminal and is reached only from a finished one. A declaration `fix` could not follow is
  refused when the configuration loads: a status that is not declared or not terminal, an unknown category,
  or a transition graph with no edge to it.
- This repository's milestones declare it as `Superseded`, with `superseded-by-decision`.

## Reversibility

Easy for an adopter, who drops the key. Here, a milestone already at `Superseded` would need another status
that fits, which is the problem this decision answers.

## Consequences

- `MILE-422` builds it: the key, the check, the repair, `SPEC-3` and `SPEC-6`, and tests for the move and for
  each refusal. `MILE-62` becomes `Superseded`.
- `Superseded` counts as finished, so a milestone that depends on one is not blocked by it.
- `.urzua/config.yaml` gains the status, its transition and the key. That file is the maintainer's to change.
- An ADR's own `Superseded` status is unrelated: a record supersedes it by name, while here a decision
  replaces the work and the items cite that decision.

## References

- Decision 4426 (the maintainer, 2026-12-22, on the org status page).
- `MILE-422`: the work this decides. `MILE-62`: the milestone that has no fitting status today.
- `ADR-96`: status computed from items. `ADR-79`: the decision that replaced `MILE-62`'s work.
- `SPEC-6`: the milestone type.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-22 | Filed `Proposed` with option A. **Why:** the maintainer answered decision 4426 on the org status page on 2026-12-22: "(a) Superseded". That decision says its answer "becomes an ADR draft for you to accept", so accepting this record is the maintainer's next act. | **structural** |
