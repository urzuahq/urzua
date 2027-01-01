---
Stable-Id: 01M2WG82N3NNCD0QBCPWH6QZEB
Status: Fixed
Found-in: "Round 7 of the 0.4.0 review"
Realized-by: test:rust/crates/urzua-cli/src/commands/init.rs#one_prefix_less_type_does_not_disarm_the_types_that_have_a_prefix@sha256:f28ffcd3df4bc16e6d1a5bf7f0e64ff87d704d09c4ed6e7dfc0eaaccc824fce5
---
# 70 — init disables the identity rules for every type when any one type lacks a prefix

## What was wrong

`BUG-61` stopped `init` proposing rules that read a record's identity from its filename when the
corpus carries no type prefix. The guard asks whether *any* proposed type lacks a prefix, and skips
the rule for the whole configuration if one does.

A repository with `docs/adr/ADR-1-x.md` (unanimous `ADR` prefix) and `docs/notes/0001-n.md` (bare
`NNNN-slug`) gets a configuration that declares `prefix: ADR` for `adr` and omits
`filename.title-consistency`, `pointer.resolution`, `pointer.target-status`,
`relation.supersession-reciprocity` and `narrative-field.stale` entirely. `ADR-1-x.md`'s H1 reads
`# 5 - Wrong`, and nothing reports it.

The guard should fire only when *no* proposed type has a prefix. The rules already skip individual
records whose filename yields no identity -- `record_id` returns `None` -- so a mixed corpus costs
nothing but the records that genuinely have no identity to read.

## Why nothing caught it

The test written with the fix, `a_corpus_with_no_prefix_is_not_offered_rules_that_cannot_fire`, uses
a single prefix-less type. With one type, `any` and `all` are the same predicate, so the test passes
against either and cannot fail against the defect.

This is the second test in two rounds that could not fail: `BUG-60`'s first attempt passed against
unfixed code because its fixture omitted `header_shape`.

## References

- `BUG-61`, whose fix introduced this.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 1 `test:` locator and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#one_prefix_less_type_does_not_disarm_the_types_that_have_a_prefix` (lines 963-989) 144327feeb35 -> 9bdb25786c56. Reason: the pinned test span's only change is the added `exclude_files: vec![]` fixture field; the behaviour this record relies on is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#one_prefix_less_type_does_not_disarm_the_types_that_have_a_prefix` (lines 1484-1514) 9bdb25786c56 -> 174669d5bdd1. Reason: init.rs: adopt proposes header_shape none with sections.required for a numbered headerless directory, excludes index.md and numberless files, and withholds rules that would examine nothing there **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init.rs#one_prefix_less_type_does_not_disarm_the_types_that_have_a_prefix` (lines 1727-1759) 174669d5bdd1 -> f28ffcd3df4b. Reason: init.rs tests: the proposed types are built with the added statuses field, empty; the assertions are unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
