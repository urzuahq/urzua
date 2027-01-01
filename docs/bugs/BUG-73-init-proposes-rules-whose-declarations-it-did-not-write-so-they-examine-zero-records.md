---
Stable-Id: 01M2WG83X4FDF5ADVSCPF7P434
Status: Fixed
Found-in: "Round 7 of the 0.4.0 review"
Realized-by: test:rust/crates/urzua-cli/src/commands/init.rs#a_rule_reading_a_declaration_init_does_not_write_is_not_proposed_observed_failing@sha256:ce400a979f406098096fddc8ffb1bd08bdfa97c6459b98b02772f45dce0ff6e5, test:rust/crates/urzua-cli/tests/check_integration.rs#init_does_not_propose_rules_that_would_examine_nothing_on_the_corpus_it_adopted@sha256:4f6552ef8fcb580937d07bff1aa45059d11ea1e0ba758f0c2ac64c058b2d5666
---
# 73 — init proposes rules whose declarations it did not write so they examine zero records

## What was wrong

`init` writes `required_fields: []` and no `known_fields`, `header_layout` or `pointer_fields`, then
proposes `field.quality`, `field.pending`, `header.field-set-consistency`,
`header.layout-consistency` and `header.pointer-field-clean` at `warn`.

All five read a declaration `init` did not write. On an adopted corpus each reports
`status: ran, records_examined: 0` -- structurally incapable of firing given the configuration `init`
itself produced.

`init` already declines to propose a rule whose required *options* it cannot supply, and (after
`BUG-70`) a rule whose identity assumption the corpus does not satisfy. The same judgement extends to
a rule whose required *declaration* `init` left empty: either propose the rule and the declaration it
needs, or do not propose the rule.

Filed rather than fixed with the rest of round 7: which declarations `init` should infer from a
corpus, versus leave to the adopter, is a design question and `ADR-33` already decided that adopt
mode proposes where to grow rather than preserving what it found.

## Why nothing caught it

Adopt mode's tests assert on the configuration `init` writes. None runs `check` with that
configuration and asserts the proposed rules reached a verdict. A config that is well-formed and
inert passes every test there is.

## Decision (2026-11-04)

`init` stops proposing the five declaration-dependent rules (`field.quality`, `field.pending`, `header.field-set-consistency`, `header.layout-consistency` and `header.pointer-field-clean`) until their declarations exist, and tells the adopter what to declare first. It infers nothing from the corpus (`ADR-33`).

## References

- `BUG-61` and `BUG-70`, the same judgement applied to options and to identity.
- `ADR-33`, on what adopt mode proposes.
- `MILE-51`, the adopt-a-foreign-corpus validation.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | Recorded the chosen fix: `init` stops proposing the five declaration-dependent rules until their declarations exist and tells the adopter what to declare first; it infers nothing from the corpus (`ADR-33`). `Status` stays `Open`. **Why:** Maintainer decision, 2026-11-04. | **substantive** |
> | 2026-11-04 | Triage: still reproduces on main; `Status` stays `Open`. `urzua init` on a two-ADR corpus, then `urzua check`, runs `field.quality`, `field.pending`, `header.field-set-consistency` and `header.pointer-field-clean` with `eligible: 0, examined: 0`. The decision of 2026-11-04 is recorded and the fix follows as its own pull request. **Why:** confirming against main before building. | **substantive** |
> | 2026-11-04 | Fixed. `init` skips a rule whose table entry declares `reads_declaration` (`field.quality`, `field.pending`, `header.field-set-consistency`, `header.pointer-field-clean`) and reports them in a `rule-applicability` notice with the declaration each needs; `header.layout-consistency` no longer exists (`header_layout` was removed). Infers nothing (`ADR-33`). Documented in `SPEC-5` (`## Proposed rules`, `0.8`). **Why:** the maintainer decision of 2026-11-04 above. | **substantive** |
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 2 `test:` locators and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#a_rule_reading_a_declaration_init_does_not_write_is_not_proposed_observed_failing` (lines 1025-1055) 2992b4f4652b -> ead460ba6b9c. Reason: the pinned test span's only change is the added `exclude_files: vec![]` fixture field; the behaviour this record relies on is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#a_rule_reading_a_declaration_init_does_not_write_is_not_proposed_observed_failing` (lines 1172-1214) ead460ba6b9c -> 38093457ceb4. Reason: Read the diff of each pinned file against main and the claim still holds. the test also asserts the newly withheld declaration-reading rules are not proposed and that header.case-variant-key still is; the original assertions are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#a_rule_reading_a_declaration_init_does_not_write_is_not_proposed_observed_failing` (lines 1552-1596) 38093457ceb4 -> a632cd681fb9. Reason: init.rs: adopt proposes header_shape none with sections.required for a numbered headerless directory, excludes index.md and numberless files, and withholds rules that would examine nothing there **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#a_rule_reading_a_declaration_init_does_not_write_is_not_proposed_observed_failing` (lines 1798-1843) a632cd681fb9 -> ce400a979f40. Reason: init.rs tests: the proposed types are built with the added statuses field, empty; the assertions are unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
