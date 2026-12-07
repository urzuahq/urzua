---
Stable-Id: 01M98DSAN0QVY885DBADHCBB5N
Status: Fixed
Found-in: 'the independent review of the MILE-381 pull request, 2026-12-07'
Realized-by: code:rust/crates/urzua-core/src/field_state.rs#holds_no_element@sha256:3be00cae565f1279d2be6501064669a60d7f849dfea9fb7bec5f579a14b6a506, test:rust/crates/urzua-cli/tests/field_formats_integration.rs#a_value_made_only_of_commas_is_blank_not_examined_clean_observed_failing@sha256:2c7a0dcc989b0b0e526fa1260041142d7b98e56a33704f69379c411aa997415e
Implements: MILE-401
---
# 258 — a value made only of commas counts as present and is examined with no element judged

## What was wrong

A header value made only of commas, such as `name: ","`, classifies as a present value, so `field.quality` passes it, and `field_values::elements` splits it into zero elements. `field.value-format` and `field.value-not-declared` each count the slot as examined and judge nothing, so they report no finding. A required field can hold junk and read as a clean pass in all three rules. This is the silent no-op class `SPEC-1` names: a check that ran on nothing looks like a check that found nothing.

## Why nothing caught it

Both rules share `field_values::elements`, and no test plants a value with no non-blank element. The fix belongs in that shared mechanism or its callers, once, not in each rule: a value with no element is not a real value, and its slot should not count as examined clean.

## The fix

`field_state` classifies a value that splits into no element (empty, or only commas and whitespace) as `Blank`, the state an empty string already had, in both `classify_with` and `classify_against_template`. The split is `field_values::elements` itself, so the reading of "no element" cannot drift from the rules that judge elements. `field.quality` then reports a required field holding `",,"` as empty, and `field.value-format` and `field.value-not-declared` leave its slot eligible and not examined, as they do for a blank value; `field.value-not-declared` had its own `trim().is_empty()` test and uses the same element check.

Blank, not a new state or a rule-specific finding: no decision record names a fourth field state, the `field_values` module already leaves a blank value to `header.required-fields` and `field.quality`, and `ADR-55` asks that a rule's `examined` count only what it actually judged. Every rule that reads a field state through `field_state` sees the same change; on this repository's corpus `urzua check docs/` reports the same findings and populations before and after, apart from the re-pinned evidence on `field_state.rs`.

## References

- `MILE-381`, which added `field.value-format` over the same element split.
- `MILE-401`, the planned change to how a `field_formats` declaration reads a comma-holding value.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Open`. **Why:** found by the independent review of the `MILE-381` pull request; filed, not fixed in that pull request. | **structural** |
> | 2026-12-07 | Fixed: a value with no element classifies as `Blank`; `## The fix` added and `Realized-by` names the planted-violation test. **Why:** the fix ships in this pull request. | **structural** |
> | 2026-12-07 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: rust/crates/urzua-core/src/field_state.rs#holds_no_element@sha256:3be00cae565f, rust/crates/urzua-cli/tests/field_formats_integration.rs#a_value_made_only_of_commas_is_blank_not_examined_clean_observed_failing@sha256:209238f57a1f Reason: holds_no_element is the shared check that reads a comma-only value as Blank, and the integration test plants ',,' in a required format field and a vocabulary field and asserts field.quality reports it while field.value-format and field.value-not-declared examine nothing **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-07 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/field_formats_integration.rs#a_value_made_only_of_commas_is_blank_not_examined_clean_observed_failing` (lines 276-320) 209238f57a1f -> 2c7a0dcc989b. Reason: cargo fmt rewrapped the planted-violation test's config replacen call across lines after it was pinned; its config, record and assertions are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
