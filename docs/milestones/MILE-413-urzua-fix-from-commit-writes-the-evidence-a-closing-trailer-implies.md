---
Stable-Id: 01M9E2T769JY2RNZHWQZ0Y4HP7
Status: Done
Phase: '1'
Track: status
Implements: —
Blocked-on: —
Depends-on: MILE-412
Realized-by: code:rust/crates/urzua-cli/src/commands/fix_from_commit.rs@sha256:38c09a5ecde31f7f2a0f4dc8e5630987a844862000b5b933de9c6bf66f51321e, code:rust/crates/urzua-core/src/fix/evidence_add.rs@sha256:cd9b5d8c49d4d11102a94246ab62e45f5d6a8728dacdac61c0ddecbb79efa7ae
---
# 413 — urzua fix --from-commit writes the evidence a closing trailer implies

## What

`urzua fix --from-commit <rev>` reads the claim trailers `MILE-412` declares on a commit and, for each record a closing trailer names, adds the code and test locators the commit changed to the record's evidence field and pins them, so `urzua fix --apply` can then compute the status from that evidence.

## Why

The maintainer asked why milestone statuses go stale when the engine is configured, relayed by central on 2026-12-09: "They shouldn't be allowed to go stale. That's what the record engine configuration is for." `status.delivery-agreement` reads only written evidence, so work that lands without anyone writing the evidence leaves the record behind: the missing piece is a claim source, not configuration. This is one of three opt-in features (`MILE-412` a claim source, `MILE-413` evidence from a commit, `MILE-414` a scheduled report); each repository turns them on in its own `.urzua/config.yaml`.

## Done means

- `urzua fix --from-commit <rev>` without `--apply` lists, per record a closing trailer names, the `code:` and `test:` locators it would add (the files the commit changed that the type's evidence field accepts); with `--apply` it adds them and pins them through the same attributed revision row `urzua fix --pin` writes, so no second pinning path exists. `rust/crates/urzua-cli/tests/fix_from_commit_integration.rs` shows both on a fixture commit. — evidence: test:rust/crates/urzua-cli/tests/fix_from_commit_integration.rs#the_dry_run_lists_the_code_and_test_locators_per_record_and_writes_nothing@sha256:afb605ff71c60b3213912bde80adf7f96b91d32f1cb28f0af45027a466a3089a, test:rust/crates/urzua-cli/tests/fix_from_commit_integration.rs#apply_adds_and_pins_through_the_pin_row_and_touches_no_other_record@sha256:487b2cb9a43f1abb7dd879aecf3b8fc206e169659c4e3fa1d05317d98ab52d05
- In `rust/crates/urzua-cli/tests/fix_from_commit_integration.rs`, a fixture commit whose trailer names one record leaves every other record's file byte-identical, and a trailer naming a record that does not resolve appears in the report's `failed` list with the reference it could not resolve. — evidence: test:rust/crates/urzua-cli/tests/fix_from_commit_integration.rs#apply_adds_and_pins_through_the_pin_row_and_touches_no_other_record@sha256:487b2cb9a43f1abb7dd879aecf3b8fc206e169659c4e3fa1d05317d98ab52d05, test:rust/crates/urzua-cli/tests/fix_from_commit_integration.rs#a_trailer_naming_no_record_is_a_failure_that_names_the_reference@sha256:0c53090d22ef6707035a6dd730eba4c76a437744e8893a889f35e5e2e8fab6fa
- In `rust/crates/urzua-cli/tests/fix_from_commit_integration.rs`, a record's `Status` line is unchanged after `urzua fix --from-commit <rev> --apply`, and changes only when `urzua fix --apply` runs next and computes it from the evidence. — evidence: test:rust/crates/urzua-cli/tests/fix_from_commit_integration.rs#status_is_unchanged_until_fix_apply_computes_it_from_the_evidence@sha256:635d9d92da2f8ede636e03cf097b0a4845a192eb9ddabf01f66db6027d29bc6f

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Planned`. **Why:** decision 2023 (org status page, 2026-12-09), the maintainer's answer: "a: file R1, R2, R3 as MILEs and build them; repos turn them on in config". | **structural** |
> | 2026-12-09 | This pull request builds `urzua fix --from-commit <rev>`: the dry run, `--apply` through the `fix --pin` row, the untouched other records, the unresolved trailer in `failed`, the unchanged `Status`. All items delivered. **Why:** the milestone's Done means, read against `fix_from_commit_integration.rs`. | **structural** |
> | 2026-12-09 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 6 locators pinned, 2 file-level, 4 scoped. Evidence: rust/crates/urzua-cli/src/commands/fix_from_commit.rs@sha256:fdd8a2562dad, rust/crates/urzua-core/src/fix/evidence_add.rs@sha256:98006c436fd3, rust/crates/urzua-cli/tests/fix_from_commit_integration.rs#the_dry_run_lists_the_code_and_test_locators_per_record_and_writes_nothing@sha256:afb605ff71c6, rust/crates/urzua-cli/tests/fix_from_commit_integration.rs#apply_adds_and_pins_through_the_pin_row_and_touches_no_other_record@sha256:487b2cb9a43f, rust/crates/urzua-cli/tests/fix_from_commit_integration.rs#a_trailer_naming_no_record_is_a_failure_that_names_the_reference@sha256:0c53090d22ef, rust/crates/urzua-cli/tests/fix_from_commit_integration.rs#status_is_unchanged_until_fix_apply_computes_it_from_the_evidence@sha256:635d9d92da2f Reason: fix_from_commit.rs and evidence_add.rs are the code of fix --from-commit, and fix_from_commit_integration.rs holds the tests that show each Done means item. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-09 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 3 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-09 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 3 items resolved) computes to Verified` -- stated `InProgress` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/fix_from_commit.rs` fdd8a2562dad -> 41d4a9bdb9e0. Reason: urzua-io lib.rs: commit_changed_files reads a merge commit against its first parent only (--diff-merges=first-parent; -m --first-parent listed every parent's diff); fix_from_commit.rs: plan resolves the rev before checking for declared trailers, so a rev that resolves to nothing is refused either way. No other function changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/fix_from_commit.rs` 41d4a9bdb9e0 -> 38c09a5ecde3, `rust/crates/urzua-core/src/fix/evidence_add.rs` 98006c436fd3 -> cd9b5d8c49d4. Reason: fix_from_commit.rs refuses a record with conflict markers and passes the type's record form; evidence_add.rs adds locators through the shared header writer; the refusals stand (BUG-307, BUG-308, BUG-309) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
