---
Stable-Id: 01M8R8GZTF21SMYNP4V13XB4W6
Status: Done
Phase: '1'
Track: schema-governance
Blocked-on: —
---
# 381 — A field can declare a pattern and a maximum length

## What

Let a record type declare, per field, a regular expression the value must match, a regular expression it must not match, and a maximum length, judged by one rule.

## Why

`field_values` checks a value against a closed list and nothing else (`docs/reference/config.md`, Record types). A field whose values are open but shaped cannot be judged: a slug that must be kebab-case, a summary with a length limit, a value that must not carry markup. Today each needs a script beside urzua, which is the coexistence `SPEC-1` calls failure, and `MILE-102`'s bar is that whatever a replaced linter checked is expressed in `.urzua/config.yaml` or dropped with a reason. The public Agent Skills format states limits of exactly this kind for its frontmatter: a lowercase hyphenated `name` of at most 64 characters, and a `description` of at most 1024 characters with no XML tags.

## Done means

- A type can declare `pattern`, `forbid_pattern` and `max_length` for a declared field; a value breaking one is a finding naming the field, the value and the declaration it breaks. An integration test shows each, and a value inside all three passes. — evidence: test:rust/crates/urzua-cli/tests/field_formats_integration.rs#each_declaration_is_a_finding_naming_field_value_and_declaration@sha256:8e721cfff1129ec393ad35c71d432f264e1e4ebdf82d5e705eaef74c4fb5d8ce, code:rust/crates/urzua-core/src/rules/field.rs#field_value_format@sha256:686862d3675978013b42de0e907d580c9e0ef80804072ad22cb8508f2fce7250
- Each element of a list or comma-separated value is judged, as `field_values` judges them. — evidence: test:rust/crates/urzua-cli/tests/field_formats_integration.rs#each_element_of_a_list_or_comma_separated_value_is_judged@sha256:d7ce4466ae9e8acf6500a105dfcfdbd30d57c79563d680d25efb40a21b755aa4
- An invalid regular expression, or a declaration on a field the type does not declare, is a load error naming it. — evidence: test:rust/crates/urzua-cli/tests/field_formats_integration.rs#a_bad_declaration_is_a_load_error_naming_it@sha256:4944b2c60cdb379d9c7d3f443cc7000f498fdf797b3663ea4dcbdbf2becaedc3, code:rust/crates/urzua-core/src/field_formats.rs#validate_one@sha256:7d4b27b403a3a19357847c288f4bf4c571515e95ef98da96b5734b7af8a27b87
- A blank, placeholder or pending value is left to `field.quality` and `field.pending` and is not also reported by this rule. — evidence: test:rust/crates/urzua-cli/tests/field_formats_integration.rs#a_blank_placeholder_or_pending_value_is_left_to_the_field_rules@sha256:3f48b9474b6dd65ba3e949b2d8fbd7f74277fb627907d293e0fbcbc0cd0102ea
- The report's population shows how many values were examined, so a declaration that matched no field is not read as a clean pass. — evidence: test:rust/crates/urzua-cli/tests/field_formats_integration.rs#the_population_counts_the_values_examined@sha256:dd42ba6c722d4656ec98b18b252bca06bfbb66910c125925144a6e618a54891e
- The configuration reference and `SPEC-3` document the keys, and `SPEC-2`'s rule table lists the rule. — evidence: spec:docs/reference/config.md, spec:docs/specs/SPEC-3-configuration.md, spec:docs/specs/SPEC-2-urzua-check.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** filed from a review of what a record type cannot yet declare, ordered by the maintainer on 2026-12-01 ("Happy with order, let's mile it out"). | **structural** |
> | 2026-12-07 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 7 locators pinned, 0 file-level, 7 scoped. Evidence: rust/crates/urzua-cli/tests/field_formats_integration.rs#each_declaration_is_a_finding_naming_field_value_and_declaration@sha256:8e721cfff112, rust/crates/urzua-core/src/rules/field.rs#field_value_format@sha256:01015856a4bf, rust/crates/urzua-cli/tests/field_formats_integration.rs#each_element_of_a_list_or_comma_separated_value_is_judged@sha256:d7ce4466ae9e, rust/crates/urzua-cli/tests/field_formats_integration.rs#a_bad_declaration_is_a_load_error_naming_it@sha256:4944b2c60cdb, rust/crates/urzua-core/src/field_formats.rs#validate_one@sha256:e1a1e4b6f264, rust/crates/urzua-cli/tests/field_formats_integration.rs#a_blank_placeholder_or_pending_value_is_left_to_the_field_rules@sha256:3f48b9474b6d, rust/crates/urzua-cli/tests/field_formats_integration.rs#the_population_counts_the_values_examined@sha256:dd42ba6c722d Reason: each locator is the test or code that delivers its Done-means item of MILE-381, observed failing when that code was broken **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-07 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (6 of 6 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-07 | Delivered in #721: `field_formats` (`pattern`, `forbid_pattern`, `max_length`) judged by `field.value-format`; `Status: Done` by `urzua harness record done`. **Why:** every Done means item carries pinned evidence; `MILE-401` records the per-element limit on prose that holds a comma. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/field.rs#field_value_format` (lines 195-282) 01015856a4bf -> 34aa20faeb37, `rust/crates/urzua-core/src/field_formats.rs#validate_one` (lines 136-192) e1a1e4b6f264 -> 7d4b27b403a3. Reason: field.rs: field_value_format judges format.units(value), the whole value when the field declares whole_value, else each element as before; no other change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-31 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/field.rs#field_value_format` (lines 195-294) 34aa20faeb37 -> 686862d36759. Reason: BUG-331: findings carry an internal identity and equal ones are counted when the harness tells new errors from old; what each rule reports, its messages and the JSON are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
