---
Stable-Id: 01M83AV7FRY1A2YV05YAYTPJPR
Status: Done
Phase: '1'
Track: roadmap-tracking
Blocked-on:
---
# 360 — A status declared paused puts a record in a paused state that is not ready and does not disagree with its children

## What

A record type may declare `statuses.paused`: the non-terminal statuses a person writes to park work
on purpose. A record in one of them gets the export state `paused`, is not `ready`, is left off
`urzua roadmap`'s ready list and the board's Ready column, and as a parent is not reported by
`state_disagrees_with_children` or `status.children-agreement` for having finished or started
children.

## Why

A consuming repository parks work with `Paused`, and urzua 0.4.13 cannot say so. With `Paused` in
`statuses.values` and in no role, the export gives the record `state: not-started` and
`ready: true`, so `urzua roadmap` and the board present parked work as ready to an agent reading
them; a paused parent with a finished child is reported as disagreeing with it, and no
configuration clears that. The repository works around it by skipping paused records in its own
check.

`statuses.blocked` does not fit. It names a status a person writes to say a record waits on another
record (`ADR-83`, `RFC-48`); `sequence.status-agreement` reports a record in a `blocked` status
that nothing blocks, so a parked record listed there is reported as wrong, and the export's state
and `ready` do not read `blocked` at all. A paused status is the opposite case: nothing blocks the
record, a person chose to stop it. It belongs beside `success`, `failure`, `progress` and `blocked`
as one more declared role, read from configuration, not a status name in Rust.

## Done means

- `statuses.paused` is validated at load: a subset of `values`, disjoint from `success`, `failure`, `progress` and `blocked`, with each violation a load error that names the status. — evidence: test:rust/crates/urzua-core/src/status_model.rs#paused_loads_and_is_validated@sha256:245c91c547c10a303ee42a0a78f837ace59f418f0c15a5d38c30b9bc6b78b76d, test:rust/crates/urzua-cli/tests/paused_statuses_integration.rs#a_paused_status_that_is_not_a_value_or_is_in_another_role_is_a_load_error_naming_it@sha256:ff869346693a180c2924c750cd6378a1d507ea00cc8ebebfceac278732ffa6a7
- A record in a declared paused status exports `state: paused` and `ready: false`, shown by a test with the same record reported `not-started` and `ready: true` when the role is not declared. — evidence: test:rust/crates/urzua-cli/tests/paused_statuses_integration.rs#a_paused_record_exports_state_paused_and_is_not_ready@sha256:4c8217bc06721d327af79343bf83cf3147ff7aff273da83d8c4470b39705fb8a
- `urzua roadmap`, whose readiness is computed apart from the export, leaves a paused record off its ready list, and a record that depends on a paused one is still waiting, each shown by a test. — evidence: test:rust/crates/urzua-cli/tests/paused_statuses_integration.rs#the_roadmap_leaves_a_paused_record_off_its_ready_list_and_a_dependent_still_waits@sha256:a14d18567a737ae249abda92c52d15dd51fd6d34ce57bde8bec81d6c6f0b33fb
- The board shows a paused record outside Ready, under its own label and count, shown by a test. — evidence: test:rust/crates/urzua-cli/tests/paused_statuses_integration.rs#the_board_shows_a_paused_record_outside_ready_under_its_own_label_and_count@sha256:548ce0f2df3f95d9bdfb823bb8ab5967d64b3cfef9c0a3de05908dbb3d31011b
- A paused parent with a finished or started child sets neither `state_disagrees_with_children` nor a `status.children-agreement` finding, while a paused child under a finished parent is still counted open, each shown by a test. — evidence: test:rust/crates/urzua-cli/tests/paused_statuses_integration.rs#a_paused_parent_disagrees_with_neither_a_finished_nor_a_started_child@sha256:37f1f7f5194dd84119e426c850a215d100f49f1278706ab0cc98a807c8b85de1, test:rust/crates/urzua-cli/tests/paused_statuses_integration.rs#a_paused_child_under_a_finished_parent_still_counts_open@sha256:c4c6e5b23b80c29004bbf608581d9dd0e4f1ec43447f91304a805df150836760
- `urzua explain --types` lists the `paused` role beside the other status roles. — evidence: test:rust/crates/urzua-cli/tests/paused_statuses_integration.rs#explain_types_lists_the_paused_role_beside_the_other_status_roles@sha256:e4eea1bb905115b22e009a2170219e555dfc9fb630e4ff6ebf8635fe0deb20cb
- `SPEC-3` documents `statuses.paused` and states that the export's state and `ready` do not read `statuses.blocked`; the export reference lists the `paused` state and the `paused` key of `children_by_state`; each spec carries a revision row. — evidence: spec:docs/specs/SPEC-3-configuration.md, spec:docs/specs/SPEC-1-cli.md, spec:docs/reference/commands.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-23 | Filed as planned work from a consuming repository's report against urzua 0.4.13; nothing built, no evidence yet. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-core/src/status_model.rs#paused_loads_and_is_validated@sha256:245c91c547c1 Reason: Pins the unit and integration tests that show each Done-means item of MILE-360 **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 7 locators pinned, 0 file-level, 7 scoped. Evidence: rust/crates/urzua-cli/tests/paused_statuses_integration.rs#a_paused_status_that_is_not_a_value_or_is_in_another_role_is_a_load_error_naming_it@sha256:ff869346693a, rust/crates/urzua-cli/tests/paused_statuses_integration.rs#a_paused_record_exports_state_paused_and_is_not_ready@sha256:4c8217bc0672, rust/crates/urzua-cli/tests/paused_statuses_integration.rs#the_roadmap_leaves_a_paused_record_off_its_ready_list_and_a_dependent_still_waits@sha256:72f432f942f8, rust/crates/urzua-cli/tests/paused_statuses_integration.rs#the_board_shows_a_paused_record_outside_ready_under_its_own_label_and_count@sha256:548ce0f2df3f, rust/crates/urzua-cli/tests/paused_statuses_integration.rs#a_paused_parent_disagrees_with_neither_a_finished_nor_a_started_child@sha256:4aaaaaa44938, rust/crates/urzua-cli/tests/paused_statuses_integration.rs#a_paused_child_under_a_finished_parent_still_counts_open@sha256:c4c6e5b23b80, rust/crates/urzua-cli/tests/paused_statuses_integration.rs#explain_types_lists_the_paused_role_beside_the_other_status_roles@sha256:e4eea1bb9051 Reason: Pins the unit and integration tests that show each Done-means item of MILE-360 **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (7 of 7 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/paused_statuses_integration.rs#the_roadmap_leaves_a_paused_record_off_its_ready_list_and_a_dependent_still_waits` (lines 138-159) 72f432f942f8 -> a14d18567a73, `rust/crates/urzua-cli/tests/paused_statuses_integration.rs#a_paused_parent_disagrees_with_neither_a_finished_nor_a_started_child` (lines 212-242) 4aaaaaa44938 -> 37f1f7f5194d. Reason: paused_statuses_integration.rs: the parent test now asserts children_by_state has no paused key when the config declares none, and the roadmap test asserts the dependent of a paused record is in wave 1; implementation tests otherwise unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
