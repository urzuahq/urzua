---
Stable-Id: 01M9GWN3SH937DYCCZFP343FCB
Status: Planned
Phase: '1'
Track: discoverability
Implements: ADR-104
Blocked-on:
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
