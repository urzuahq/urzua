---
Stable-Id: 01M8SVHQF4J3SCCXMER4W07THJ
Status: Done
Phase: '1'
Track: integrations
Blocked-on: —
---
# 399 — urzua check --stdin-path judges a proposed edit against a given commit, with no work-tree discovery

## What

`urzua check --stdin-path` takes a commit to judge against: the config, the `authority` table, the record's previous version and every linked record are read from that commit, not discovered from the work tree, and decider logins come from that commit.

## Why

garita's reply to urzua's RFC-13 answers: "garita calls urzua once at the merge base and once at the tip, so `--stdin-path` needs a way to read its config, the authority table, the previous version and linked records at a given commit, with no work-tree discovery (RFC-13 open question a). Logins come from the commit it's run at." This replaces the committed-`HEAD` wording in MILE-391.

## Done means

- A test judges the same proposed content against two commits whose config and authority tables differ, and the two reports differ exactly as those commits do, with a dirty work tree that would give a third answer. — evidence: test:rust/crates/urzua-cli/tests/check_stdin_at_integration.rs@sha256:f10eb5b80ff936b1e5ea5405a9ce29d1404030f22db5792d7ed4b5995efcb7cd
- The report's `scope` names the commit it judged against. — evidence: test:rust/crates/urzua-cli/tests/check_stdin_at_integration.rs@sha256:f10eb5b80ff936b1e5ea5405a9ce29d1404030f22db5792d7ed4b5995efcb7cd
- Without the new option, `--stdin-path` behaves as it does today, shown by the existing stdin tests passing unchanged. — evidence: test:rust/crates/urzua-cli/tests/check_stdin_integration.rs@sha256:0f6d996ac5087974f12f7808e05120feac9853027c92a50780641e00bdca5e03

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** garita's reply to urzua's answers on garita RFC-13, 2026-12-01, asked for this; filed as planned work, not built. | **structural** |
> | 2026-12-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/tests/check_stdin_at_integration.rs@sha256:d87082be6d6c, rust/crates/urzua-cli/tests/check_stdin_integration.rs@sha256:0f6d996ac508 Reason: Ran each pinned test: check_stdin_at_integration.rs judges one proposal against two commits and names the commit in scope.at, and its assertions went red when the session read the work tree or dropped scope.at; check_stdin_integration.rs is unchanged from main and passes **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-02 | Delivered in #709: `urzua check --stdin-path --at <rev>`, with the three Done means items evidenced and `Status: Done`. **Why:** the PR builds the option and its tests. | **structural** |
> | 2026-12-02 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` d87082be6d6c -> a7322fb5103d. Reason: check_stdin_at_integration.rs gains a_missing_path_is_reported_missing_from_the_commit_not_the_working_tree; the three tests the Done means items cite are unchanged and pass. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-02 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` a7322fb5103d -> f3f8f1f04d52. Reason: check_stdin_at_integration.rs: the wording test covers the three locator messages, the citation message and a locator containing the phrase; the three tests the Done means items cite are unchanged and pass. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` f3f8f1f04d52 -> 75e41e7ad967. Reason: BUG-255 appended three tests to the file (fsmonitor, smudge and process-filter scripts in the judged commit never run); the tests MILE-399 cites are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` 75e41e7ad967 -> f0a988b50d8c. Reason: BUG-255 appended a fourth test (worktree-only config smudge); the tests MILE-399 cites are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` f0a988b50d8c -> 937ea68cd6bc. Reason: BUG-255 added two more tests to the file and a helper; the tests MILE-399 cites are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` 937ea68cd6bc -> 5afae21bc765. Reason: check_stdin_at_integration.rs adds the equals-sign, non-UTF-8 and old-git driver tests (BUG-255) and splits the script helper so a test can pass its own urzua command; the MILE-399 tests are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` 5afae21bc765 -> 005a15164e80. Reason: check_stdin_at_integration.rs adds three inherited GIT_CONFIG_PARAMETERS tests and a helper, and the old-git test unsets GIT_CONFIG_PARAMETERS (BUG-255); the MILE-399 tests are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` 005a15164e80 -> f10eb5b80ff9. Reason: check_stdin_at_integration.rs appends four BUG-255 tests (a caller_state snapshot, hook_fixture and judged_under_hook_env helpers) that run --at with an inherited GIT_WORK_TREE, GIT_DIR, GIT_INDEX_FILE, and a linked worktree's GIT_DIR plus GIT_INDEX_FILE; no existing test changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
