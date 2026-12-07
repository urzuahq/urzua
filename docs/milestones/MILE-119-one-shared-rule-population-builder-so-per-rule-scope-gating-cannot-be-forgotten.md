---
Stable-Id: 01M6CXZVGSSA8BEM1D0QTQKFE5
Status: Done
Phase: '0'
Track: governance-process
Realized-by: code:rust/crates/urzua-core/src/rules/shared.rs#scoped_census_records@sha256:3e213b7760aa7081aff5ac9de9c0f009553a6b7efe86a9e224b1c0d2ea3d5077, test:rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope@sha256:7974896ce5e99b34af96be6f3c79f5f58e15c66b388bbd1e6c26e5c5c4a5db38
---
# 119 — One shared rule-population builder, so per-rule scope gating cannot be forgotten

## What

Route every rule in `rust/crates/urzua-core/src/rules.rs` through one shared population builder that
applies scope gating once: a `header_shape: none` type, an unreadable header, and the other
out-of-scope cases are classified `OutOfScope` there, not re-derived inside each rule. Add a
table-driven test that iterates over every shipped rule (the registered rule set, not a hand-picked
list) on a fixture type declaring `header_shape: none` and asserts each reports `OutOfScope`, or
carries a documented exemption, for that type, so a future rule that skips the builder fails the test
without anyone remembering to write one.

## Why

Each rule builds its own population and must separately remember to gate on `has_no_header()` before
treating an absent region as unreadable. The same defect has been fixed one rule at a time: `BUG-98`
(`header.required-fields` and the shape itself), `BUG-124` (a config rule with no `none` exemption),
`BUG-137` (`migrate::schema_report`), `BUG-142` (`field.quality`, `field.pending`, and
`header.required-fields`' slot loop) and `BUG-147` (four more rules, on an open PR). `BUG-142` and
`BUG-147` each say in "Why nothing caught it" that the prior fix was scoped to the rules a review pass
happened to look at. Review rounds 9 to 26 each found three or four bugs with no downward trend, the
signature of instance fixes applied to a mechanism that keeps producing the defect. `AGENTS.md`'s
review loop, step 4, says to fix the mechanism. `BUG-125` is the precedent: the same collapse of distinct
states found in three rules was fixed once in the shared mechanism, not three times at the call sites.
`BUG-128` is adjacent (config-lint coverage of `none` types) and is not counted as an instance.

## Done means

- Every header-reading rule is gated through one shared builder, `scoped_census_records` in `rules/shared.rs`. — evidence: code:rust/crates/urzua-core/src/rules/shared.rs#scoped_census_records@sha256:3e213b7760aa7081aff5ac9de9c0f009553a6b7efe86a9e224b1c0d2ea3d5077
- That builder classifies a `header_shape: none` type, an unreadable header and the other out-of-scope cases as `OutOfScope` once. — evidence: code:rust/crates/urzua-core/src/rules/shared.rs#scoped_census_records@sha256:3e213b7760aa7081aff5ac9de9c0f009553a6b7efe86a9e224b1c0d2ea3d5077, test:rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope@sha256:7974896ce5e99b34af96be6f3c79f5f58e15c66b388bbd1e6c26e5c5c4a5db38
- A table-driven test iterates every shipped rule over a `header_shape: none` type and fails for a rule that examines it. — evidence: test:rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope@sha256:7974896ce5e99b34af96be6f3c79f5f58e15c66b388bbd1e6c26e5c5c4a5db38

## References

- `BUG-98`, `BUG-124`, `BUG-137`, `BUG-142`, `BUG-147` -- the per-rule instances.
- `BUG-125` -- precedent for fixing a recurring class once in the shared mechanism.
- `ADR-50` -- `header_shape: none`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-02 | Filed. **Why:** `header_shape: none` gating has been fixed per rule five times and each fix covered only the rules a pass looked at; filed to fix the population mechanism once, with a test that covers every rule. | **substantive** |
> | 2026-11-04 | `Realized-by` added and `Status` Planned -> Done. **Why:** the work is merged in #136: every header-reading rule is gated through `scoped_census_records`, and a table-driven test iterates every shipped rule over a `header_shape: none` type. Checked against this record's Done means and the code; the record never carried its own delivery evidence, and `status.delivery-agreement` (`MILE-183`) reads evidence under a not-done `Status` as a disagreement. | **structural** |
> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. The criteria are those the delivered work met, checked against `Realized-by` and the code; `Status` stays Done. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope` (lines 3342-3455) 60033116789c -> 88bdb8265ec6. Reason: Read the diff of the pinned test: every_header_reading_rule_reports_a_header_none_type_as_out_of_scope gained one config arm giving embodiment.claim-expired the periods and anchor_field it needs to load, and its assertions are unchanged, so the test still requires every non-exempt rule in the table, the two new expiry rules included, to count a header_shape none type as out of scope. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope` (lines 3477-3593) 88bdb8265ec6 -> 70b0e1a35141. Reason: Read the diff of each re-pinned file against main and the claim still holds. check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope: the generated rules config gains an arm declaring back_pointer_paths and extensions for code.dangling-bug-reference; no assertion changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/shared.rs#scoped_census_records` (lines 9-45) 2775fec529d5 -> 6a3090da489d. Reason: shared.rs: scoped_census_records returns the no-header outcome for a headerless type, still counted out of scope **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/shared.rs#scoped_census_records` (lines 9-45) 6a3090da489d -> 3e213b7760aa. Reason: shared.rs: scoped_census_records returns the type's header_out_of_scope for a headerless type, still counted out of scope **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope` (lines 3491-3607) 70b0e1a35141 -> 1a3343ae108c. Reason: Adds declared target types for reference fields (MILE-259). config.rs: a pointer_fields entry may be {name, targets} (the typed parse keeps only names), Config gains a skipped pointer_targets map, RelationPair gains optional target_types, a new load error InvalidPointerTargets; every other key unchanged. rules: new rule pointer.target-type (catalog.rs, pointer.rs, table.rs, default-on at error, not-enabled when nothing is declared); relation.rs cross-type-disallowed defers to it for a claim outside target_types. graph.rs lists relation-pair edges. fix.rs, migrate.rs, property.rs, type_scope.rs, sequence.rs: test fixtures add the new fields only. check_integration.rs: the header-none fixture declares a target list so the new rule is exercised. SPEC-3 documents the keys. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope` (lines 3491-3607) 1a3343ae108c -> b68b46c9b609. Reason: check_integration.rs: merged main, whose header-none census fixture declares Parent as {name, targets}; this branch adds field_values to the same fixture so field.value-not-declared is held to the out-of-scope census **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-20 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope` (lines 3491-3610) b68b46c9b609 -> d78c8597d372. Reason: section.decided-body-changed was added: a RULE_ constant in catalog.rs, a RuleDef entry in table.rs, a module line in rules.rs, DecidedBodyOpts in options.rs, two RuleSetting options and a load check in config.rs, the merge base's copy read for the new rule in check.rs, one id in NOT_YET_RELEASED and a header-none test arm in the integration tests, and SPEC-3 and SPEC-2 prose and rows. Existing rules and every claim each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope` (lines 3491-3611) d78c8597d372 -> ff71382b50b6. Reason: Read the diff of each pinned file; MILE-378 adds evidenced_by and the evidence.accepted-uncited rule, and no existing behaviour changes. rules.rs: declares the evidence module and the rule id constant. rules/table.rs: one RuleDef entry for the rule (options statuses, tiers; population record). rules/catalog.rs: the rule id in the catalog list. rules/back_pointer.rs: the evidence collector also records each Verifies: citation's file and line in a new test_citations map; the existing code and test sets are unchanged. config.rs: the statuses and tiers rule options and their option-table entries. report.rs: an optional evidenced_by on the explain report and an evidenced_by list on each exported record. commands/explain.rs: a record id resolves to its record's path (a path that exists wins) and a record path gains evidenced_by. commands/export.rs: each exported record carries evidenced_by, with a notice if the Verifies: comments cannot be read. commands/check.rs: the back-pointer sources are read when this rule is the only one selected. tests/check_integration.rs: the every-rule fixture declares tiers for the new rule. SPEC-3: a new section documents the rule's options. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#every_header_reading_rule_reports_a_header_none_type_as_out_of_scope` (lines 3491-3611) ff71382b50b6 -> 7974896ce5e9. Reason: this test's fixture also declares `field_formats` so field.value-format is held to the out-of-scope census (MILE-381); its assertions are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
