---
Stable-Id: 01M7FW6543EQ20WQ97EB59PGA0
Status: Done
Phase: '1'
Track: write-path
Blocked-on: null
Last-audited: 2026-12-28
---
# 267 — Built-in templates carry a revision log the tools can append to

## What

Ship a revision log with a first row in every built-in template, and let `fix --apply` and `reverify --apply` append to an empty log table.

## Why

A walkthrough of 2026-11-15 followed only the user documentation with the released binary. A record made by `urzua new` from the built-in decision template could not take `fix --apply` because it has no revision log, and adding an empty table failed for having no row to append after.

## Done means

- A record created by `urzua new` from each built-in profile accepts `fix --apply` with no hand edit, shown by a test per profile. — evidence: test:rust/crates/urzua-cli/tests/runnable_actions_integration.rs#an_adr_from_the_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:db5459de86e92dedfdd6b7bc2a0a5253740d59503d05555512b020e54e2d7546, test:rust/crates/urzua-cli/tests/runnable_actions_integration.rs#an_rfc_from_the_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:421ad380f07f74ea55bbb238c4a39ef51bcbd880fe042b3022274dc17a28de92, test:rust/crates/urzua-cli/tests/runnable_actions_integration.rs#a_spec_from_the_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:85fc2be8866199947d16af48fd159787ce335391e8ec9e1dbfadd3e6927e5567, test:rust/crates/urzua-cli/tests/runnable_actions_integration.rs#a_prd_from_the_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:431c4893bd9d34852d3ebd6e996473490e7f4942c138992f37f14a33ed991fb3, test:rust/crates/urzua-cli/tests/profile_writes_integration.rs#a_record_from_every_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:24a1e372991697dfedded02eda9e77b9b4dfdb8eba426672bdff9b7b8b2ff3ab
- An empty revision-log table receives its first row. — evidence: test:rust/crates/urzua-cli/tests/runnable_actions_integration.rs#an_empty_revision_log_table_receives_its_first_row@sha256:652ec6db9c6d8b17914fedcc5f8bd8eb3b485c21e71e24ccb64bb94541abc1f0

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-11-16 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 2 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-11-16 | Delivered in #548: each Done-means item cites the test that shows it, and `urzua fix --apply` computed `Status: Done` from that evidence. **Why:** the PR that delivers a milestone records it. | **structural** |
> | 2026-12-27 | The first item also cites a test that runs over every built-in profile, read from the list `urzua init` prints. The item's words and `Status` are unchanged. **Why:** `BUG-325`: the four tests it cited name four profiles, and records of `skill` and `command`, added later, did not take `fix --apply`. | **structural** |
> | 2026-12-27 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/profile_writes_integration.rs#a_record_from_every_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:24a1e3729916 Reason: the test failed for skill and command before the fix and passes for all seven profiles on it **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-28 | Re-verified (attested by beauwilliams, identity: gh-verified, actor: agent): 6 locators re-resolved, 6 hash-checked, 0 spec locators checked by git history only. Evidence: rust/crates/urzua-cli/tests/runnable_actions_integration.rs#an_adr_from_the_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:db5459de86e9, rust/crates/urzua-cli/tests/runnable_actions_integration.rs#an_rfc_from_the_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:421ad380f07f, rust/crates/urzua-cli/tests/runnable_actions_integration.rs#a_spec_from_the_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:85fc2be88661, rust/crates/urzua-cli/tests/runnable_actions_integration.rs#a_prd_from_the_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:431c4893bd9d, rust/crates/urzua-cli/tests/profile_writes_integration.rs#a_record_from_every_built_in_profile_takes_fix_apply_with_no_hand_edit@sha256:24a1e3729916, rust/crates/urzua-cli/tests/runnable_actions_integration.rs#an_empty_revision_log_table_receives_its_first_row@sha256:652ec6db9c6d Reason: read both Done-means items against the 6 tests they cite and ran those 6, all pass: 4 take fix --apply on a record of adr, rfc, spec and prd, 1 does so for each of the 7 profiles the binary lists (skill and command have no log and take the field with no row, by revision_log required false), and 1 gives an empty log table its first row **Why:** the claim was 1 days old against a 45-day period. | **evidence** |
> | 2026-12-28 | States what the test over every built-in profile shows: a new record of each takes `fix --apply`. It does not show that each template carries a log; `skill` and `command` have none, and `urzua init` writes that their types require none. The items' words and `Status` are unchanged. **Why:** the review of pull request 940. | **structural** |
