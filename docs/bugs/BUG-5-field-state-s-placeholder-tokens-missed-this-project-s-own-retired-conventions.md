---
Status: Fixed
Stable-Id: 01M1ZF57J080NMEH2FZ6W6E044
Found-in: planning MILE-79 (a guarded edit command), reasoning through why the ADR-38 incident (Author silently reverted to a placeholder, undetected until a much later corpus-wide check) wasn't caught by field.quality despite field.quality running on every check
Realized-by: code:rust/crates/urzua-core/src/field_state.rs@sha256:1622678e0fe0a2e5af105b4ae6b85638e143008d3fd4067ba154ea5d7758bbf7, test:rust/crates/urzua-core/src/field_state.rs@sha256:1622678e0fe0a2e5af105b4ae6b85638e143008d3fd4067ba154ea5d7758bbf7, test:rust/crates/urzua-core/src/field_state.rs#retired_project_placeholder_conventions_are_placeholder_not_present@sha256:93bd89a306f7a4462d5e6d89612bb354976646abfd0502a4018b5934a54ae327, test:rust/crates/urzua-core/src/rules/field.rs#field_quality_flags_a_retired_placeholder_as_an_error@sha256:6ebe9d8381f273a3e0fd683f0f1fcefa7e281a7d1184d41ba953b9954eeef647
---
# 5 — field_state's placeholder tokens missed this project's own retired conventions

## What was wrong

`field_state::classify`'s `PLACEHOLDER_TOKENS` list only covered the generic, unedited template
text (`"name"`, `"yyyy-mm-dd"`, `"tbd"`, `"todo"`) -- it never included `(project lead)`/`(session
author)`, this project's own placeholder convention used before MILE-78's identity backfill. A
field holding that exact text classified as `FieldState::Present`, indistinguishable from a real
name. So when `Author` on ADR-38 was hand-edited back to `(project lead)` this session, `field.quality`
-- which runs on every `check`, required for `adr`'s `Author` field -- had no way to flag it, and the
regression sat undetected until a much later, unrelated corpus review found it by eye.

## Why nothing caught it

A test locked the bug in as intended behavior: `a_real_value_that_contains_a_placeholder_substring_
is_not_flagged` asserted `classify(Some("(project lead)")) == FieldState::Present`, written (correctly,
at the time) to prove a real value merely containing a placeholder substring shouldn't be flagged --
but `(project lead)` was never actually a "real value example," it was this project's own live
placeholder text, and nobody revisited that test once the backfill made the string retired rather
than current. A test asserting a specific value's classification needs to be re-examined when that
value's own status in the corpus changes, not just left as a historical snapshot.

## References

- `field_state.rs`'s `PLACEHOLDER_TOKENS` -- the fix, plus the corrected test.
- MILE-78 -- the identity backfill that retired `(project lead)`/`(session author)` as live values,
  making them recognizable placeholders rather than merely "another string."
- ADR-38 -- the record whose `Author` regression this bug explains, though the fix lives here, not
  as an ADR amendment.
- MILE-79 -- the milestone whose planning surfaced this; `urzua edit`'s design remains separate and
  unbuilt, since this fix (not a new write path) is what actually closes this incident.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-07 | Fixed and shipped: added `(project lead)`/`(session author)` to `PLACEHOLDER_TOKENS`; corrected the test that had asserted the bug as intended behavior. **Why:** found live while planning MILE-79 -- the actual write-path design wouldn't have prevented this specific incident, but strengthening the classifier `field.quality` already runs unconditionally does. | **substantive** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: rust/crates/urzua-core/src/field_state.rs@sha256:d46c56def01e, rust/crates/urzua-core/src/field_state.rs@sha256:d46c56def01e, rust/crates/urzua-core/src/rules.rs@sha256:355dd5bf590d Reason: Pinned the files as they are now after checking each against the record it evidences: publish-release.yml still builds and uploads the archives itself (BUG-28), new_record.rs still renders only the configured YAML header and new_integration.rs still holds the test that a blockquote template does not override it (BUG-3), waiver.rs is_active still parses Expires as a date (BUG-31), prepare-release.yml still hands knope's nothing-to-release exit to release-guard.sh instead of failing (BUG-33), ci.yml's changeset job still reads the label live (BUG-34), knope.toml still releases from changesets only (BUG-35), main.rs and check_integration.rs still emit doctor as JSON (BUG-4), release-guard.test.sh still plants an unmatched-package fragment and asserts a nonzero exit (BUG-48), field_state.rs still carries the retired placeholder tokens (BUG-5), and generate-rule-table.py and the Makefile rule-table-check target still compare SPEC-2's rule table with the shipped rule set (BUG-52). BUG-29 and BUG-30 are not in this batch because the filename.title-consistency code they cite moved out of rules.rs. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/field_state.rs` d46c56def01e -> 40e69d96006a. Reason: field_state.rs reads a type's declared placeholder words when given, else the same compiled-in tokens. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/field_state.rs` 40e69d96006a -> cb856694a3b6. Reason: field_state.rs adds is_blank_value (no letter or digit in any script) and classify is unchanged; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/field_state.rs` cb856694a3b6 -> bc254c840275. Reason: field_state.rs reads a Markdown link with no text as blank; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/field_state.rs` bc254c840275 -> c6e7a582b17f. Reason: field_state.rs adds default_vocabulary_of, which names the vocabulary that reads a value as a marker, for doctor; classification is unchanged. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/field_state.rs` c6e7a582b17f -> 703b101454db. Reason: field_state.rs replaces default_vocabulary_of with vocabularies_of, which names every vocabulary that reads a value as a marker and whether the type listed it itself, for doctor; classification is unchanged. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/field_state.rs` 703b101454db -> 17c0d8d23ca4. Reason: field_state.rs: comment wording only (no record id). The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/field_state.rs` 17c0d8d23ca4 -> 08f2054ab9ce. Reason: field_state.rs: classify_with and classify_against_template read a value with no comma-separated element (empty, or only commas and whitespace) as Blank through a new holds_no_element helper over field_values::elements, where only an empty trimmed value was Blank before; the classify doc says so. Placeholder, pending and present readings are unchanged, so the claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/field_state.rs` 08f2054ab9ce -> 8eb8c5a7c90e. Reason: Read the diff of each pinned file. new_record.rs: option defaults skip the status field and fields a relation role or a status require or forbid rule names, take the first option only when the declared vocabulary lists it, and treat a placeholder part as no list; scaffold_record_detailed and ScaffoldSpec.option_defaults let header.scaffold-mismatch compare without them. new.rs and report.rs: the new report lists option_defaults. record.rs: harness record new empties the option-default fields in the scaffold snapshot so finish lets the author change them. field_state.rs: is_template_placeholder added, nothing else changed. explain_types.rs: the type template lists option_defaults. The claims these records evidence still hold. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/field_state.rs` 8eb8c5a7c90e -> 1622678e0fe0. Reason: Read the diff of each pinned file. new_record.rs: first_option refuses a whole value wrapped in angle brackets or backticks; is_decided_field now reads the status the record starts at, so a require rule that includes it no longer decides the field; the unit tests are unchanged. field_state.rs: is_template_placeholder reads the type's vocabularies through vocabularies_of, so declared pending words count. SPEC-12 and SPEC-13 document these rules and option_defaults. The claims these records evidence still hold. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 2 `test:` locators and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | `Realized-by` lost `test:rust/crates/urzua-core/src/rules.rs`, which the pin run had just pinned. **Why:** review of PR 433: `rules.rs` is now a module root holding shared test fixtures and no test about placeholder tokens, so pinning it vouched for nothing this record claims. The four remaining locators still evidence the fix: the `field_state.rs` code and test, `retired_project_placeholder_conventions_are_placeholder_not_present` and `field_quality_flags_a_retired_placeholder_as_an_error`. | **substantive** |
> | 2026-11-17 | The rows of 2026-11-17 (re-baseline) describe intermediate states of the pull request for `MILE-322` and `MILE-324` that the final change does not contain: a `field_state::default_vocabulary_of` function. The final change writes such a field empty and lists it in `to_fill`, has no such flag or function, leaves `is_record_reference`'s visibility as on main, and keeps a present but empty `Expires` expired, as releases 0.4.7 and 0.4.8 do. The earlier rows stay as history. **Why:** review of that pull request asked that rows naming designs absent from the final tree be closed. | **structural** |
