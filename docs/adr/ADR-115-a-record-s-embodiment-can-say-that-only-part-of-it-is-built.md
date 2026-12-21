---
Stable-Id: 01MACJVVSCKE4EFYV2K6NE4BAG
Status: Proposed
Date: 2026-12-21
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
---
# 115 — A record's Embodiment can say that only part of it is built

## Context

A record's `Embodiment` is one value for the whole record, computed by `embodiment.consistency`
from the declared tier ladder (`embodiment.tiers` in `.urzua/config.yaml`: `Verified` from `test`
evidence, `Implemented` from `code`, `Specified` from `spec`). A decision with several parts, of
which some are built and some are not, has no value that says so. `BUG-300` records the defect, found
on an adopter corpus (daydreamsai/taskmarket, 2026-12-18) and reported in two parts:

- **With no `Realized-by`.** The record is judged on source back-pointers alone (`MILE-149`). A
  single `Implements:` comment anywhere lifts it to `Implemented`. The adopter's ADR (its 0635)
  computed `Implemented` although only its per-environment card binding is built. Its per-wallet
  registration indexes, locks and config are still per chain.
- **With `Realized-by`.** The ladder ranks locators by kind, so naming the built half computes
  `Verified`, and naming only the spec computes `Specified`. Neither is true, and no evidence the
  record can carry makes it true.

The adopter now records build status in a dated amendment, which no rule reads. That is the
hand-written tracking urzua exists to replace (`ADR-101`).

urzua already models partial delivery for milestones. `statuses.delivery.items` declares a
checklist section whose items each name their evidence, and the status is computed from the items:
`partial_status` when some items resolve and some do not (`ADR-96`, `MILE-215`). That mechanism is
declared per type in configuration, but no type uses it for `Embodiment`.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. A `Partial` tier: a declared ladder state meaning "some evidence, not all", reached when a record has back-pointer evidence and no `Realized-by` | One new declared state; small engine change | Says nothing about *which* part is built; with `Realized-by` the ladder still cannot tell half from whole, so it fixes only the first half of `BUG-300` |
| B. Require `Realized-by` before `Implemented` or `Verified`; back-pointers alone compute at most `Specified` | Removes the over-credit from one stray comment; easy to explain | The adopter showed it does not fix the second half: with `Realized-by`, a half-built decision still computes `Verified`. It also reverses `MILE-149` for every corpus that relies on back-pointers |
| C. Itemised embodiment: a record type may declare an items section (for an ADR, its decision points), each item naming its own evidence, reusing `statuses.delivery.items`. The record's `Embodiment` is computed from its items: every item at a tier gives that tier, mixed items give a declared partial state, and back-pointers count for the item they cite | Says exactly which part is built; reuses a mechanism the engine already has and that this repository runs on milestones; configuration-driven, so a type that declares no items is unchanged; covers both halves of `BUG-300` | Larger change: the items reader must serve `Embodiment` as well as `Status`; back-pointers need an item reference (`Implements: ADR-12#2`); adopters must write their decision points as items to benefit |

## Decision

**Proposed, not decided:** the maintainer decides. The recommendation is option C, with option A's
partial state as the value it computes for mixed items.

*In the context of* decisions that are built in parts, *facing* an `Embodiment` that is one value
per record and can only over-credit or under-credit such a decision, *we propose* that a record type
may declare an items section whose items each name their evidence (the `statuses.delivery.items`
shape reused for `Embodiment`), with the record's `Embodiment` computed from its items and a
declared partial state for mixed items, and that a back-pointer may cite one item. *We aim to*
let a record say which part of it is built, from evidence. *We accept* a larger change than a new
tier, and decision records written with their points as items.

Option B is not recommended on its own: it trades over-crediting for under-crediting and reverses
`MILE-149`. Option A alone fixes only the back-pointer half.

## Reversibility

Moderate. Every part is declared in configuration: a type that declares no items, and a ladder
with no partial state, behave exactly as today. Walking it back means removing the declarations
and the reader's `Embodiment` path. Records written with items would keep their items as plain
text.

## Consequences

- `embodiment.consistency` computes from items where a type declares them, and the report names
  which items are at which tier.
- A partial state joins the declared ladder. Rules that read `claims_built` tiers (the delivery
  rules, `embodiment.requires-accepted-status`) must say how they treat it.
- `Implements:` and `Verifies:` back-pointers gain an optional item reference. An unscoped
  back-pointer on an itemised record counts for no single item, and is reported as such rather than
  lifting the whole record.
- `BUG-300` is fixed by building this, with planted tests for both halves: a stray back-pointer and
  a half-named `Realized-by`.
- `MILE-149` stands for records whose type declares no items.
- Left open for the maintainer, and to settle before this is built:
  - The ladder is first-match over one evidence kind per tier, and a partial state has no evidence
    kind, so it needs a new configuration shape, not only a new tier.
  - Items that are all built but at different tiers (Verified and Implemented) should take the
    lowest tier; partial is for built items beside items at Specified or Not started.
  - Whether the partial state is `claims_built`, which decides how the delivery rules and
    `embodiment.requires-accepted-status` treat it.
  - How a record-level `Realized-by` combines with per-item evidence on an itemised record.
  - An ADR is frozen once `Accepted`, so item evidence kept in its body would need an amendment for
    each update, or must live outside the frozen text.
  - Item identity: a positional `ADR-12#2` shifts when items are edited, and `#` already marks a
    symbol in a `path#Symbol` locator.
  - The severity of an unscoped back-pointer on an itemised record, and what happens to existing
    records that carry one.
  - `statuses.delivery.items` computes lifecycle `Status`, not `Embodiment`, so the reuse covers the
    item parser and resolver; the computation is new.

## References

- `BUG-300`: the defect this answers.
- `MILE-149`, `MILE-128` and `MILE-146`: back-pointer evidence.
- `ADR-96` and `MILE-215`: per-item evidence for milestones, the mechanism reused.
- `ADR-101`: the replacement bar.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-21 | Filed `Proposed` with options A to C and a recommendation (C, computing option A's partial state for mixed items). **Why:** the org orchestrator relayed the adopter's two reports and asked on 2026-12-21 (decision 4413) for "BUG-300's decision record (cover partial embodiment, per 4409)". The decision is the maintainer's. | **structural** |
> | 2026-12-21 | Listed the questions left open under Consequences. **Why:** the independent review of head 4279fc7 on pull request 894 found them glossed over; none changes the options or the recommendation. | **structural** |
