---
Stable-Id: 01M7KB8P5NNR17N4JW7VWZN8N8
Status: Done
Phase: '1'
Track: schema-governance
Blocked-on: null
---
# 319 — A requirement can depend on any field's value, not only the status

## What

Let a type declare that fields are required or forbidden when another declared field holds given values, with the same rule that judges the status-keyed form today.

## Why

`statuses.require` and `statuses.forbid` take `when:` as a list of status values and nothing else (`status_model.rs`). A repository that keeps one type with a field distinguishing its kinds cannot say that one kind must leave a pointer empty or must carry an extra field; its only route is a separate record type per kind, which is a modelling choice the configuration should not force.

## Done means

- A requirement entry can name a field and the values of it that trigger the entry, alongside or instead of status values, shown by a test where a field is required for one value and forbidden for another. — evidence: test:rust/crates/urzua-cli/tests/field_values_integration.rs#a_field_is_required_for_one_value_and_forbidden_for_another@sha256:3568ff896c86ebc6d817b1f69c73028a02d03aaa4aaceb4a75922874a9b55160
- The finding names the triggering field and value, and the existing status-keyed entries keep their meaning without a configuration change. — evidence: test:rust/crates/urzua-cli/tests/field_values_integration.rs#a_status_and_two_field_conditions_are_all_named_in_field_order@sha256:8fb68cda861692e9f09a3364853dc53d2f4e3195bf7c9186af40b92b81743cb7, test:rust/crates/urzua-cli/tests/check_integration.rs#declared_statuses_are_enforced_end_to_end@sha256:a907e0b1e48e96373c41f5ff7abfe722c66924e2d53731b825d18d35f491deb2
- A condition on a field the type does not declare, or on a value outside that field's declared vocabulary where one exists, is a load error. — evidence: test:rust/crates/urzua-cli/tests/field_values_integration.rs#a_condition_on_an_undeclared_field_or_value_is_a_load_error@sha256:181f76b4af25b33c17582b8ced0ec175c67677bb2740c11d8a6cbc7503b82200
- The configuration reference shows one example of each form. — evidence: spec:docs/reference/config.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-16 | Initial record, `Status: Planned`. **Why:** Reported on 2026-11-16 by an agent setting up a new adopting repository on release 0.4.6, relayed at the maintainer's request; checked against the code the same day. | **structural** |
> | 2026-12-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 4 locators pinned, 0 file-level, 4 scoped. Evidence: rust/crates/urzua-cli/tests/field_values_integration.rs#a_field_is_required_for_one_value_and_forbidden_for_another@sha256:3568ff896c86, rust/crates/urzua-cli/tests/field_values_integration.rs#a_status_and_two_field_conditions_are_all_named_in_field_order@sha256:8fb68cda8616, rust/crates/urzua-cli/tests/check_integration.rs#declared_statuses_are_enforced_end_to_end@sha256:a907e0b1e48e, rust/crates/urzua-cli/tests/field_values_integration.rs#a_condition_on_an_undeclared_field_or_value_is_a_load_error@sha256:181f76b4af25 Reason: Evidence for MILE-319's items from #570, which shipped when_field **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-01 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (4 of 4 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-01 | Delivered by #570 (`when_field` on `statuses.require` and `forbid`, with the load errors and the config reference example); this row records that the record had stayed `Planned` after it shipped. | **structural** |
