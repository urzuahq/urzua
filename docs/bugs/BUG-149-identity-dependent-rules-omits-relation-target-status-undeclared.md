---
Stable-Id: 01M37DNT002P07Y8HC0KQG96N3
Status: Fixed
Found-in: "A /code-review v0.3.0...main pass, round 27"
Realized-by: test:rust/crates/urzua-cli/src/commands/init.rs#a_corpus_with_no_prefix_is_not_offered_rules_that_cannot_fire@sha256:2dda8fb6946f63f3a99e4e11de249789c6a3640b8e26c5ea6fabe1e742e583ef
---
# 149 — IDENTITY_DEPENDENT_RULES omits relation.target-status-undeclared

## What was wrong

`IDENTITY_DEPENDENT_RULES` lists the rules `init`'s adopt mode should not propose on a prefix-less
corpus, because they resolve references through a `RecordIndex` that is empty when no record has a
filename-derived identity. `relation_target_status_undeclared` resolves references through exactly the
same `RecordIndex` mechanism (via the shared `for_each_resolved_status_target` helper, `BUG-144`) as
`pointer_target_status`, which is in the list -- but `relation_target_status_undeclared` itself was
missing. `urzua init` on a prefix-less repo would propose `relation.target-status-undeclared: warn`,
and `urzua check` would forever report it `ran` while resolving zero references -- the exact "rule
loads, reports ran, examines nothing" failure class this list exists to prevent (`BUG-61`).

## Why nothing caught it

`relation_target_status_undeclared` was added after `IDENTITY_DEPENDENT_RULES` was last reviewed
(`RFC-45`/`ADR-63`), and nothing re-checked whether every rule sharing the reference-resolution
mechanism was still represented in the list.

## Fix

Added `RULE_RELATION_TARGET_STATUS_UNDECLARED` to `IDENTITY_DEPENDENT_RULES`.

## References

- `BUG-61` -- the original defect class this list exists to prevent.
- `BUG-144` -- `for_each_resolved_status_target`, the shared mechanism both rules depend on identity
  through.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-24 | Filed and fixed in one pass, found by a full-release code review. **Why:** a rule added after this list's last review shared the exact identity-dependency shape the list exists to track, and was missed. | **substantive** |
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 1 `test:` locator and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#a_corpus_with_no_prefix_is_not_offered_rules_that_cannot_fire` (lines 991-1023) ff03c4b54c4a -> 6ef287fc50cf. Reason: the pinned test span's only change is the added `exclude_files: vec![]` fixture field; the behaviour this record relies on is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#a_corpus_with_no_prefix_is_not_offered_rules_that_cannot_fire` (lines 1138-1170) 6ef287fc50cf -> 4ae5d14d012a. Reason: Read the diff of each pinned file against main and the claim still holds. the test now asserts header.case-variant-key is still proposed instead of header.required-fields, which adopt withholds; its other assertions are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#a_corpus_with_no_prefix_is_not_offered_rules_that_cannot_fire` (lines 1516-1550) 4ae5d14d012a -> 4f31ce6c47c3. Reason: init.rs: adopt proposes header_shape none with sections.required for a numbered headerless directory, excludes index.md and numberless files, and withholds rules that would examine nothing there **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#a_corpus_with_no_prefix_is_not_offered_rules_that_cannot_fire` (lines 1761-1796) 4f31ce6c47c3 -> 2dda8fb6946f. Reason: init.rs tests: the proposed types are built with the added statuses field, empty; the assertions are unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
