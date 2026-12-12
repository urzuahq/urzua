---
Stable-Id: 01M82JQFE3N10A9C8PJA58AWVD
Status: InProgress
Phase: '1'
Track: harness
Implements: ADR-105
Blocked-on:
---
# 356 — harness status reports a bundle hook entry the lock does not list

## What

`urzua harness status` reports a hook entry the current bundle wants that `.urzua/harness.lock` does not list, as it reports a locked entry that is not wired. Today `status_entries` (`rust/crates/urzua-cli/src/harness/mod.rs`) walks only the lock's entries, so a repository installed before a release that adds an entry (the two AskUserQuestion entries of `ADR-105`) shows nothing for it in `status`.

## Why

An independent review of #622 (the `MILE-354` branch) showed that `MILE-354`'s premise, that `status` already reports such an entry, was wrong; `MILE-354` made the session-start check report it. Making `status` report it changes the exit code and the outcome of a CI run for a repository with an older lock, which is a design call, so it is filed here rather than made in that PR.

## Done means

- In a repository whose lock predates a bundle hook entry that settings do not wire, `urzua harness status` reports that entry with a state that is not `ok`; shown by a binary test that fails without the change. — evidence: test:rust/crates/urzua-cli/tests/harness_integration.rs#status_reports_a_bundle_hook_entry_the_lock_does_not_list_and_settings_do_not_wire@sha256:ea7d766d99352cb554f073d970bdecd4caa807fd7fb59aedaa3cf7957a41495f
- An entry the lock does not list but settings already wire, a missing settings file, and a repository whose lock matches the bundle report nothing new; shown by binary tests. — evidence: test:rust/crates/urzua-cli/tests/harness_integration.rs#status_reports_nothing_new_for_a_wired_unlisted_entry_a_missing_settings_file_or_a_matching_lock@sha256:152c164444d86ea80a58aa1c3eeac73983c1cf9d63f9c0edacb91210629edf28
- The decision on whether the new state changes `status`'s exit code is recorded in an ADR or in this milestone's revision log with the maintainer's quoted instruction.
- An entry the lock does not list but settings wire with an edited body (the handler word kept) is reported, by both `urzua harness status` and the session-start check (`hook_entry_problems`), as a locked entry edited the same way is ("hash differs"), by comparing it with the hash the bundle wants; shown by a binary test for each that fails without the change. Found in the independent reviews of #622 and #625. — evidence: test:rust/crates/urzua-cli/tests/harness_integration.rs#status_reports_a_wired_unlisted_entry_whose_body_was_edited@sha256:6e1d1db052ea6adde826d70f33f56a757452f91ae9024a6777a3e8115ea41ab8, test:rust/crates/urzua-cli/tests/harness_integration.rs#session_start_names_a_wired_unlisted_entry_whose_body_was_edited@sha256:b8b538790e5c9a1045e089394db7c739579a60a68d3add5770e6b92dfa198685

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-22 | Done-means item added: an entry the lock does not list but settings wire with an edited body gets no finding, in `harness status` or in the session-start check. **Why:** the independent review of #622 found it, and the review of #625 reproduced it in the session-start check. | **substantive** |
> | 2026-12-10 | Three of four Done-means items delivered (status reports an unlisted entry that settings do not wire as `missing` and one wired with an edited body as `modified`; the session-start check names an edited unlisted body, "hash differs"). Remaining: the exit-code decision. `status` now exits 1 for these states, as for any non-`ok` item; no maintainer instruction on record settles that, so the item awaits one. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 4 locators pinned, 0 file-level, 4 scoped. Evidence: rust/crates/urzua-cli/tests/harness_integration.rs#status_reports_a_bundle_hook_entry_the_lock_does_not_list_and_settings_do_not_wire@sha256:ea7d766d9935, rust/crates/urzua-cli/tests/harness_integration.rs#status_reports_nothing_new_for_a_wired_unlisted_entry_a_missing_settings_file_or_a_matching_lock@sha256:c2e13c121f40, rust/crates/urzua-cli/tests/harness_integration.rs#status_reports_a_wired_unlisted_entry_whose_body_was_edited@sha256:6e1d1db052ea, rust/crates/urzua-cli/tests/harness_integration.rs#session_start_names_a_wired_unlisted_entry_whose_body_was_edited@sha256:b8b538790e5c Reason: tests plant a lock that predates the AskUserQuestion entries and show status and session-start report them **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 4 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-10 | `Implements: ADR-105` added; `Status` set to InProgress by `urzua fix`. **Why:** the entries this milestone reports are the ones ADR-105 added, and `diff.source-requires-record` asks a source change for a record that implements a decided one. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/harness_integration.rs#status_reports_nothing_new_for_a_wired_unlisted_entry_a_missing_settings_file_or_a_matching_lock` (lines 1415-1433) c2e13c121f40 -> 152c164444d8. Reason: mod.rs gained status_unlisted_entries, which reports a bundle entry the lock does not list, and run.rs hook_entry_problems gained a hash comparison for a wired unlisted entry; the rest of each file is unchanged, and the claim still holds. harness_integration.rs gained tests and test helpers, the existing tests are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
