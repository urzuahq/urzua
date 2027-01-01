---
Stable-Id: 01MB7XDBFT4G2XZB73A4TS7SVH
Status: Fixed
Found-in: "ci of pull request 967, run 53097070600, 2027-01-01: one test failed on the id it had just generated"
Realized-by: test:rust/crates/urzua-core/src/field_state.rs#a_generated_id_that_happens_to_hold_four_ns_is_present@sha256:b952185c064d8e21e4a5e56cf56c79fa9261b442b044d2604093b2c240d07092
Implements:
---
# 335 — A generated Stable-Id holding four N's in a row is reported as a placeholder

## What was wrong

`urzua new` wrote a milestone and `urzua check` reported it: "field 'Stable-Id' is Placeholder -- not a real, present value". `is_placeholder_reference` in `field_state.rs` looked for `nnnn` anywhere in the value, to catch an unedited `RFC-NNNN`. A `Stable-Id` ends in 16 random characters out of 32, so about one id in 80,000 holds `NNNN` by chance. The finding then asks a person to change an id that must not change, and where `field.quality` is an `error` the record fails `check`.

## Why nothing caught it

The function's comment said that four `n`s in a row are in no real value, and no test tried an id. The suite makes thousands of ids a run, so a failure was due now and then, and looks like a flaky test.

## Fix

`NNNN` counts only as a whole word: `RFC-NNNN`, `ADR-1, ADR-NNNN` and `docs/rfc/RFC-NNNN-slug.md` are still placeholders, and an id that holds it is a value.

## References

- `rust/crates/urzua-core/src/field_state.rs` (`is_placeholder_reference`); `BUG-5`, the placeholder conventions before it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2027-01-01 | Filed `Fixed` with its fix. **Why:** found in CI, and the test was seen failing before the fix. | **substantive** |
> | 2027-01-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: test:rust/crates/urzua-core/src/field_state.rs@sha256:e04003fb86ae Reason: the fix and its test are in this file **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-01 | Pin moved to another locator (attested by beauwilliams, identity: gh-verified, actor: agent): `test:rust/crates/urzua-core/src/field_state.rs`@sha256:e04003fb86ae2c5a6530edc3476be5fc7ca5741eaec899145b03647660249b95 -> `test:rust/crates/urzua-core/src/field_state.rs#a_generated_id_that_happens_to_hold_four_ns_is_present`@sha256:b952185c064d8e21e4a5e56cf56c79fa9261b442b044d2604093b2c240d07092. Reason: narrowed to the one test: two ids that hold NNNN are values, four unedited references are placeholders; seen failing before the fix **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
