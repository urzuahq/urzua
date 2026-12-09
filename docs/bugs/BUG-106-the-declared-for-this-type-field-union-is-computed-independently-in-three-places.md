---
Stable-Id: 01M33QPNXNC0ARDJAP27B5HGDH
Status: Fixed
Found-in: "A /code-review v0.3.0...main pass, reviewing everything landed for the 0.4.0 release"
Realized-by: test:rust/crates/urzua-core/src/config.rs#declared_fields_unions_required_and_known@sha256:6a08aca8fef39b8258ab332fb21875583c03053b4d2418f2d9befbd636bb7648
---
# 106 — the declared for this type field union is computed independently in three places

## What was wrong

"A type's declared fields" (`required_fields` **∪** `known_fields`) was computed independently in
three places: `check.rs`'s `declared_fields_by_type`/`known_fields_by_type` builder, and
`rules::config_pointer_field_not_known`'s own inline union. `rules.rs`'s own `declared_slots` doc
comment already noted "`config.pointer-field-not-known` already unions the two" — documenting the
duplication without removing it. If the union rule ever changed (a new field kind, a casing policy),
only some call sites would get updated, and `field.untrimmed-value` and
`config.pointer-field-not-known` could start disagreeing about which fields a type declares — the
exact shape of the earlier, already-fixed defect where `field.untrimmed-value` was wired to the wrong
projection of this same union.

## Why nothing caught it

Each computation was three lines and looked cheap enough to write inline rather than extract, and each
individually was correct. Nothing compared the two computations to each other, so a divergence would
only surface as two rules disagreeing about one field on one record — which is exactly how the earlier
projection-wiring bug was found, by inspection rather than a test.

## What changed

`RecordTypeConfig::declared_fields()` (`config.rs`) is the one definition. `check.rs`'s
`declared_fields_by_type` builder and `rules::config_pointer_field_not_known` both call it.

## References

- `RFC-39` — names this exact class of drift for value comparisons; this is the same class one level
  up, for a config projection.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-22 | Filed and fixed in one pass. **Why:** found by a full-release code review; a mechanical extraction with no design decision to defer. | **substantive** |
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 1 `test:` locator and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs#declared_fields_unions_required_and_known` (lines 4151-4181) 79057f66868f -> f7b2584fedb2. Reason: Read the diff of each pinned span since the old pin and the claim still holds. config.rs#declared_fields_unions_required_and_known: the test's Config or report fixture literal gained newly added default fields (for example roadmap, attestation, new, discovery, harness, authority, permanent, rules_selected, include_untracked), assertions unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs#declared_fields_unions_required_and_known` (lines 5265-5297) f7b2584fedb2 -> 1597b4ec6b02. Reason: config.rs adds the vocabulary rule options (implements_marker, verifies_marker, comment_leaders, trailing_comment_leaders, closing_verbs, rejected_values), the suppression type's rejected_values and waiver_fields, and their load checks. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs#declared_fields_unions_required_and_known` (lines 5579-5612) 1597b4ec6b02 -> 6e3e2fd3b397. Reason: config.rs: RecordTypeConfig gains the optional field_values map, validated at load by field_values::validate; every other key and default is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs#declared_fields_unions_required_and_known` (lines 5836-5870) 6e3e2fd3b397 -> 625e9fac7e7d. Reason: Read the diff of each pinned file. config.rs#declared_fields_unions_required_and_known: a test fixture's RecordTypeConfig literal sets the new `recursive` field to false; no code or assertion changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs#declared_fields_unions_required_and_known` (lines 5845-5880) 625e9fac7e7d -> 9ff4cc8b744c. Reason: config.rs test symbol: its RecordTypeConfig literal gains `field_formats: None` (MILE-381); its assertions are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs#declared_fields_unions_required_and_known` (lines 5855-5891) 9ff4cc8b744c -> bb287822f876. Reason: rust/crates/urzua-core/src/config.rs#declared_fields_unions_required_and_known: the RecordTypeConfig/struct literal in this item gains `schedule: None` or the new `schedule` field for the new per-type key; no behavior changed (MILE-410) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs#declared_fields_unions_required_and_known` (lines 6034-6072) bb287822f876 -> 6a08aca8fef3. Reason: merging mile-380-name-ids (which carries main's schedule block, MILE-410) into this branch: table.rs holds both schedule.past-target and the three folder rules with both declares_* gates; config.rs RecordTypeConfig holds both schedule and the folder layout keys; discovery.rs, check.rs, new.rs, document_model.rs and report.rs hold this branch's folder-record reading on top of the base; the rule-list test counts 87 rules; SPEC-3 and SPEC-12 hold both sides' sections. What these records cite is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
