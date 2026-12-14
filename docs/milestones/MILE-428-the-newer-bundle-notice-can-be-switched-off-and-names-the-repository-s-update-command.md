---
Stable-Id: 01M9V6X1F3WDX77W8YHWTTAWQE
Status: Done
Phase: '1'
Track: discoverability
Implements: ADR-78
Blocked-on:
---
# 428 — The newer-bundle notice can be switched off and names the repository's update command

## What

The session-start check's existing line "the installed bundle (X) is newer than this binary (Y): update urzua" can be turned off with `harness.version_notice: false` (default on, as today), and names the repository's own command when `harness.update_command` is set.

## Why

An agent running an out-of-date binary needs to know what to run, and a repository that handles it another way needs to silence the line. The maintainer's direction, relayed by the central session on 2026-12-14 (ref 3736 correction): turn the nudge off or change it, and show a repo-set update command instead of the bare "update urzua".

## Done means

- The newer-bundle line is on by default and `harness.version_notice: false` removes it; an equal or older bundle never prints it. — evidence: test:rust/crates/urzua-cli/tests/harness_review3_integration.rs#the_newer_bundle_notice_is_on_by_default_and_a_config_switch_turns_it_off@sha256:94353facd6a96d429776018ef87ca6e58aabbf0a65fbdf4177e497b59e3c49b3
- `harness.update_command` is shown in the line when set, and the wording is unchanged when it is not. — evidence: test:rust/crates/urzua-cli/tests/harness_review3_integration.rs#the_newer_bundle_notice_names_the_repositorys_update_command_when_it_sets_one@sha256:37e11e46e962cdbe17e12a4c766689d13af568bb54706bc991583264d268d8eb
- An equal or older bundle says nothing about updating the binary, even with `update_command` set. — evidence: test:rust/crates/urzua-cli/tests/harness_review3_integration.rs#an_equal_or_older_bundle_says_nothing_about_updating_the_binary@sha256:4a28cea9a651cde7241d1a945e01776d0eaafe71fa5b13acc5b98f1d041a2a8a
- Both keys load, round-trip, and reject a non-boolean or empty value; documented in `SPEC-3`, `SPEC-24` and `docs/reference/agent-harness.md`. — evidence: test:rust/crates/urzua-core/src/harness.rs#reads_the_notice_switch_and_the_update_command@sha256:b2a74a167afd910637624faca51e9b0ef13b91a7d1124e6ec73455d8290351c2, spec:docs/specs/SPEC-3-configuration.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-14 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-cli/tests/harness_review3_integration.rs#the_newer_bundle_notice_is_on_by_default_and_a_config_switch_turns_it_off@sha256:94353facd6a9, test:rust/crates/urzua-cli/tests/harness_review3_integration.rs#the_newer_bundle_notice_names_the_repositorys_update_command_when_it_sets_one@sha256:37e11e46e962, test:rust/crates/urzua-cli/tests/harness_review3_integration.rs#an_equal_or_older_bundle_says_nothing_about_updating_the_binary@sha256:4a28cea9a651 Reason: each Done means item cites the test that proves it; the newer-bundle tests were observed failing on the code before the change (notice not switchable, update_command ignored), and the core parse test was written alongside the fields **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-14 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 4 items resolved), lowest evidence tier Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-14 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-core/src/harness.rs#reads_the_notice_switch_and_the_update_command@sha256:b2a74a167afd Reason: the core parse test for version_notice and update_command (defaults, values, rejected non-boolean and empty) is pinned beside the three session-start tests **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-14 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (4 of 4 items resolved), lowest evidence tier Verified` -- stated `InProgress` disagreed with the computed value `Done`. | **structural** |
