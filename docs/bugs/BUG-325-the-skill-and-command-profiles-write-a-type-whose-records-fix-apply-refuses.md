---
Stable-Id: 01MAWJQG3XABS2H6FSSMG3SJQ4
Status: Fixed
Found-in: 0.5.2
Realized-by: test:rust/crates/urzua-cli/tests/fix_revision_log_required_integration.rs#not_required_a_log_that_exists_takes_its_row_and_a_missing_one_is_said@sha256:c050322d6f3b22435e108146d860040a3950528ff5ac8bf8cee4b6ff7d6f3435, test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_log_that_is_not_required_takes_its_row_and_a_missing_one_is_said@sha256:af53830c621924a08bb999356cfaa424df9b625a29cc5f73d50bc0b093687955, test:rust/crates/urzua-cli/tests/profile_writes_integration.rs#a_record_of_every_built_in_profile_that_has_a_log_gets_the_row@sha256:5b11823d7a34a7ed7b250e61701b00f50f44d8d280108038867adc874bbe63c3, test:rust/crates/urzua-cli/tests/profile_writes_integration.rs#a_record_from_every_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:24a1e372991697dfedded02eda9e77b9b4dfdb8eba426672bdff9b7b8b2ff3ab
Implements:
---
# 325 — The skill and command profiles write a type whose records fix --apply refuses

## What was wrong

A record that `urzua new` makes from the built-in `skill` or `command` profile could not take `urzua fix --apply`. With
`Embodiment` and `Realized-by` added to the type's `known_fields` and an `Embodiment` to recompute, the run answered
`partial-failure`: "record has no Revision log section ... declare revision_log: {required: false} on the type to
apply without a log". The templates of these two profiles have no revision log, and the types `urzua init` wrote for
them declared nothing about one, so the default, a required log, held. Records of the other five profiles were not
affected: their templates carry a log.

The key that message names had a defect of its own. With `required: false`, `fix --apply` and `supersede --apply` wrote no
row even into a record that had a log, and the report said nothing of the missing row. A log started by
`fix --rebaseline` or `fix --pin` was passed over by the next `fix --apply`.

## Why nothing caught it

The tests of `fix --apply` on a record of a built-in profile name `adr`, `rfc`, `spec` and `prd` one by one. `skill`
and `command` were added later, and nothing tied those tests to the list of profiles.

The test of `required: false` used a record without a log only.

## References

- `MILE-267`, whose first item says that a record of each built-in profile takes `fix --apply`; `MILE-402`, which added
  the two profiles.
- `SPEC-5`, the built-in profiles; `SPEC-3`, `revision_log`; `ADR-15`, "Reversibility".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-27 | Filed `Fixed`, with its test in `Realized-by`. **Why:** reproduced on 0.5.2. | **structural** |
> | 2026-12-27 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/profile_writes_integration.rs#a_record_from_every_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:24a1e3729916 Reason: the test failed for skill and command before the fix and passes for all seven profiles on it **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-28 | Adds the log that `required: false` passed over, with its tests. **Why:** the review of pull request 940 reproduced it on a `skill` record, where this fix made the key the written default. | **substantive** |
> | 2026-12-28 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-cli/tests/fix_revision_log_required_integration.rs#not_required_a_log_that_exists_takes_its_row_and_a_missing_one_is_said@sha256:c050322d6f3b, test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_log_that_is_not_required_takes_its_row_and_a_missing_one_is_said@sha256:af53830c6219, test:rust/crates/urzua-cli/tests/profile_writes_integration.rs#a_record_of_every_built_in_profile_that_has_a_log_gets_the_row@sha256:5b11823d7a34 Reason: each of these tests failed on the engine before the change to required: false and passes on it **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
