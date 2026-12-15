---
Stable-Id: 01M9GWN3SH937DYCCZFP343FCB
Status: Planned
Phase: '1'
Track: discoverability
Implements: ADR-104
Blocked-on:
Priority: P2
---
# 418 — The rule-types-never-judged notice gives a specific reason per entry and rule options that narrow a rule's answer are each tested

## What

The `rule-types-never-judged` notice names, for each listed type, the specific reason the rule never judges it, and every rule option that narrows a rule's answer to which types it judges is covered by a test that varies it.

## Why

`MILE-341` made the notice read each rule's own answer, which gave it one generic reason sentence. For `header.required-fields` on a `header_shape: none` type the sentence says no declaration is on the type, when the cause is that the type has no header. Only `types:`, `scope:` and the `fields` of `pointer.target-status` are tested; a reviewer made `judges_pointer_status_fields` ignore `fields` and every test passed until one was added for it.

## Done means

- A rule's answer carries a reason for each type it does not judge, and the notice prints that reason per entry instead of one sentence for all; shown by a test with a headerless type and a type missing a declaration.
- Every rule option that changes which types a rule judges (`date_fields`, `date_order`, `periods`, `statuses`, `accepted_statuses`, `decision_types` besides those already covered) has a test that varies it and compares the answer with the records the rule examined.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-10 | Review of PR 816: `types:` on `embodiment.pin-stale` and `header.required-fields` is now covered by `a_rule_option_that_narrows_a_rule_narrows_its_answer_to_what_it_examines`, and `pin_stale_integration.rs` varies `types:` with stale pins in two types. A rule that reads records before it runs, as `pin-stale` does, had its population and examined records ignore `types:` until `load_stale_pins` applied it; the other options in the second item are still untested. | **structural** |
