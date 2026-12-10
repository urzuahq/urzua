---
Stable-Id: 01M98CPF333PCTHRTCZBA0R3VY
Status: Done
Phase: '1'
Track: schema-governance
Blocked-on: —
---
# 401 — A field format can judge a whole value that holds a comma

## What

Let a `field_formats` declaration judge a field's whole value instead of each comma-separated element, so a length limit or pattern on prose applies to the prose as a whole.

## Why

`MILE-381` judges each element of a comma-separated value, as `field_values` does. That is right for a list field such as tags, but a scalar of prose is split at every comma: a 1100-character `description` holding a comma passes a `max_length: 1024`, because each part is shorter. The Agent Skills format's 1024-character `description` limit, the case `RFC-52` names, is exactly this. The split also gives a false positive on `pattern`: `description: Reads PDFs, fast` with `pattern: '^[A-Z]'` reports that 'fast' does not match, although the description begins with a capital letter. The header reads a YAML list and a comma-holding scalar as the same text, so telling them apart, or declaring the unit, is a design call, not a correction.

## Done means

- A record type can declare that a field's format applies to its whole value; a `description` of 1100 characters holding a comma is then a `field.value-format` finding under `max_length: 1024`, shown by an integration test. — evidence: test:rust/crates/urzua-cli/tests/field_formats_integration.rs#whole_value_judges_the_value_as_one_string_and_other_fields_keep_elements@sha256:0dcf9bc9623d49ff28021984c304f5308530dcb414242fb3d254b0db28cc8dc7, code:rust/crates/urzua-core/src/field_formats.rs#units@sha256:d88e5556d5901d0553ed3adc00c75000bad28b34b28d7a64499e14b9ed16b218
- Under the same declaration, `description: Reads PDFs, fast` with `pattern: '^[A-Z]'` is not a `field.value-format` finding, shown by the same integration test. — evidence: test:rust/crates/urzua-cli/tests/field_formats_integration.rs#whole_value_judges_the_value_as_one_string_and_other_fields_keep_elements@sha256:0dcf9bc9623d49ff28021984c304f5308530dcb414242fb3d254b0db28cc8dc7
- A field declared without it keeps `MILE-381`'s per-element judging, shown by the same test. — evidence: test:rust/crates/urzua-cli/tests/field_formats_integration.rs#whole_value_judges_the_value_as_one_string_and_other_fields_keep_elements@sha256:0dcf9bc9623d49ff28021984c304f5308530dcb414242fb3d254b0db28cc8dc7
- The configuration reference and `SPEC-3` document the choice. — evidence: spec:docs/reference/config.md, spec:docs/specs/SPEC-3-configuration.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`. **Why:** found while building `MILE-381`, whose Done-means asks for per-element judging; the gap is left for a decision. | **structural** |
> | 2026-12-07 | Widened: the Why and a Done means item add the `pattern` false positive (`description: Reads PDFs, fast` against `^[A-Z]` reports 'fast'). `Status` unchanged. **Why:** found by the independent review of #721; this widens the record from evidence, not from a maintainer scope change. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: rust/crates/urzua-cli/tests/field_formats_integration.rs#whole_value_judges_the_value_as_one_string_and_other_fields_keep_elements@sha256:7d44615a4f35, rust/crates/urzua-core/src/field_formats.rs#units@sha256:d88e5556d590 Reason: whole_value test and FieldFormat::units pinned as evidence for MILE-401 **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (4 of 4 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/field_formats_integration.rs#whole_value_judges_the_value_as_one_string_and_other_fields_keep_elements` (lines 338-376) 7d44615a4f35 -> 0dcf9bc9623d. Reason: test file reformatted by cargo fmt after it was pinned; no behavior change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
