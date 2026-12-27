---
Stable-Id: 01MAWJQG3XABS2H6FSSMG3SJQ4
Status: Fixed
Found-in: 0.5.2
Realized-by: test:rust/crates/urzua-cli/tests/profile_writes_integration.rs#a_record_from_every_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:24a1e372991697dfedded02eda9e77b9b4dfdb8eba426672bdff9b7b8b2ff3ab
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

## Why nothing caught it

The tests of `fix --apply` on a record of a built-in profile name `adr`, `rfc`, `spec` and `prd` one by one. `skill`
and `command` were added later, and nothing tied those tests to the list of profiles.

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
