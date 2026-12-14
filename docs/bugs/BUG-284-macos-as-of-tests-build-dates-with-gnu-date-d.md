---
Stable-Id: 01M9V7SKF4WS3KH2JS02H1DXA5
Status: Fixed
Found-in: 'CI run 49374248285 (the nightly `full` workflow, macOS, shard 2 of 3), 2026-12-14; the same failures on run 49143775579 (2026-12-13)'
Realized-by: test:rust/crates/urzua-cli/tests/portable_test_helpers_integration.rs#a_date_offset_is_computed_without_the_system_date@sha256:9e839bf4d67f662f5876eb11ec1815fe2e430504b65b5b125c67b571bab76043
Implements:
---
# 284 — macOS: as_of tests build dates with GNU date -d

## What was wrong

`as_of_integration`'s `day()` ran `date -u -d '<n> days' +%Y-%m-%d`, which is GNU-only. On macOS it returned an empty string, so `--as-of ''` was passed and a waiver's `Expires` was blank: `claim_ages_are_measured_against_as_of` panicked at `Option::unwrap()` on a missing `findings`, `check_as_of_past_a_waivers_expiry_...` saw one unwaived finding where it expected none, and `no_flag_leaves_the_report_unchanged_...` saw a null `as_of.source`.

## Why nothing caught it

The same file already had `common::date_days_ago`, computed in Rust, but `day()` kept its own copy that shells out; only macOS shows the difference.

## References

- Fix: `common::day_offset(n)` computes the date in Rust (`civil_from_days`), `day()` calls it, and `date_days_ago` is built on it. Test: `a_date_offset_is_computed_without_the_system_date` pins `civil_from_days` and `day_offset`; it did not compile before the helper existed. Not run on macOS itself.
- The fix was verified on Linux only; the next macOS nightly `full` run is the real check.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-14 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/portable_test_helpers_integration.rs#a_date_offset_is_computed_without_the_system_date@sha256:9e839bf4d67f Reason: the test proves the fix named in the record **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-14 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
