---
Stable-Id: 01MA4W896NDDPCD0HD3YB8EVX8
Status: Open
Found-in: 'an adopter corpus, daydreamsai/taskmarket (its ADR 0635, revision row of 2026-12-09), relayed by the org orchestrator on 2026-12-18'
Realized-by:
Implements:
---
# 300 — A single source back-pointer lifts a record with no Realized-by to Implemented, though only part of it is built

## What was wrong

In daydreamsai/taskmarket, an ADR (its 0635) has no `Realized-by` field. `embodiment.consistency`
therefore computed its `Embodiment` from source back-pointers alone and recorded `Implemented` (the
revision row of 2026-12-09). Only half of that decision is built: the per-environment card binding
is done, while the per-wallet registration indexes, locks and config are still per chain. One
`Implements:` comment anywhere in the source is enough to make a record compute as fully built.

This is the behaviour `MILE-149` specified. The doc comment on `embodiment_consistency` in
`rust/crates/urzua-core/src/rules/embodiment.rs` states it: "A record with no `Realized-by` field
that a back-pointer cites is judged on that evidence alone". A back-pointer says that some code
realizes part of the record. It cannot say that all of the record is realized, so treating it as the
whole claim over-credits the record.

The adopter suggested two remedies:
- treat a record whose only evidence is back-pointers as a partial or unknown tier, not `Implemented`;
- require `Realized-by` before a record can compute to `Implemented`.

Adding `Realized-by` does not fix it either (Taskmarket's addendum, 2026-12-18). The default tier
ladder ranks locators by kind: `spec`, then `code`, then `test`. Naming the built half of that ADR
in `Realized-by` computes `Verified`, and naming only the spec computes `Specified`. There is no way
to say that part of a decision is built, whatever evidence the record carries. Taskmarket now records
build status in a dated amendment instead. Their suggestions for this half:
- a partial tier;
- locators scoped to one decision point, so evidence counts for that point and not the whole record.

So the defect is wider than back-pointers: `Embodiment` is one value for the whole record. The
decision record has to cover both paths.

Any of these changes what `MILE-149` and the tier ladder decided, so the choice needs a decision record before the fix.
It might be a configuration option, which would keep the engine config-driven.

## Why nothing caught it

The back-pointer path (`MILE-128`, `MILE-146`, `MILE-149`) was designed and tested for the question
"is anything realized?", and its tests in `rust/crates/urzua-core/src/rules/embodiment.rs` (for
example `a_back_pointer_lifts_a_specified_record_to_implemented_observed_failing`) assert that one
back-pointer lifts a record to `Implemented`. No test or record asked whether one pointer covers a
record with several parts. This repository's own records mostly carry `Realized-by`, so the gap
showed only on an adopter corpus that relies on back-pointers.

## References

- `rust/crates/urzua-core/src/rules/embodiment.rs`: `embodiment_consistency` and its use of
  `back_pointer_evidence` for a record with no `Realized-by`.
- `MILE-149`, which specified the current behaviour; `MILE-128` and `MILE-146`.
- `ADR-115` (Proposed): the decision record that weighs the remedies, the adopter's further
  suggestions included. The fix follows the maintainer's decision.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-18 | Filed `Open`. **Why:** reported by the org orchestrator from Taskmarket on 2026-12-18 as a medium-priority finding: "One 'Implements: ADR-NNNN' marker anywhere makes a record look fully built. Their suggestions: treat back-pointer-only records as Partial or Unknown, or require Realized-by before Implemented." | **structural** |
> | 2026-12-18 | Scope widened: `Realized-by` cannot express a partly built decision either, since the tier ladder ranks locators by kind. Added the adopter's two further suggestions, a partial tier and locators scoped to one decision point. `Status` unchanged. **Why:** Taskmarket's addendum, relayed by the org orchestrator on 2026-12-18: "adding Realized-by doesn't fix it either ... There's no way to say part of a decision is built. Their suggestions: a Partial tier, or locators scoped to one decision point." | **structural** |
> | 2026-12-21 | Wording corrected after the second-agent review of pull request 892: the quoted sentence is attributed to the code comment that states it, not to `MILE-149`'s text, and the sentence citing `ADR-101` for tier-collapse is removed, as `ADR-101` does not say it. References now name `ADR-115`. `Status` unchanged. **Why:** the review of head c23ae38 on pull request 892 found both claims overstated. | **structural** |
