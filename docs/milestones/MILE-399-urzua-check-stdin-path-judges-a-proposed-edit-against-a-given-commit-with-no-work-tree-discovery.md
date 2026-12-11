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

- A test judges the same proposed content against two commits whose config and authority tables differ, and the two reports differ exactly as those commits do, with a dirty work tree that would give a third answer. — evidence: test:rust/crates/urzua-cli/tests/check_stdin_at_integration.rs@sha256:f3f8f1f04d527f57c8f56ed3e427497a9338f5fa645c461087c2d7cfdd643fef
- The report's `scope` names the commit it judged against. — evidence: test:rust/crates/urzua-cli/tests/check_stdin_at_integration.rs@sha256:f3f8f1f04d527f57c8f56ed3e427497a9338f5fa645c461087c2d7cfdd643fef
- Without the new option, `--stdin-path` behaves as it does today, shown by the existing stdin tests passing unchanged. — evidence: test:rust/crates/urzua-cli/tests/check_stdin_integration.rs@sha256:f93527e7f6219c18188e550ae77e06efa8f9f330e3ebf698f4640c4f2c0a46af

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** garita's reply to urzua's answers on garita RFC-13, 2026-12-01, asked for this; filed as planned work, not built. | **structural** |
> | 2026-12-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/tests/check_stdin_at_integration.rs@sha256:d87082be6d6c, rust/crates/urzua-cli/tests/check_stdin_integration.rs@sha256:0f6d996ac508 Reason: Ran each pinned test: check_stdin_at_integration.rs judges one proposal against two commits and names the commit in scope.at, and its assertions went red when the session read the work tree or dropped scope.at; check_stdin_integration.rs is unchanged from main and passes **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-02 | Delivered in #709: `urzua check --stdin-path --at <rev>`, with the three Done means items evidenced and `Status: Done`. **Why:** the PR builds the option and its tests. | **structural** |
> | 2026-12-02 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` d87082be6d6c -> a7322fb5103d. Reason: check_stdin_at_integration.rs gains a_missing_path_is_reported_missing_from_the_commit_not_the_working_tree; the three tests the Done means items cite are unchanged and pass. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-02 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_at_integration.rs` a7322fb5103d -> f3f8f1f04d52. Reason: check_stdin_at_integration.rs: the wording test covers the three locator messages, the citation message and a locator containing the phrase; the three tests the Done means items cite are unchanged and pass. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_stdin_integration.rs` 0f6d996ac508 -> f93527e7f621. Reason: Read the diffs. main.rs: check, explain, fix, reverify and waive declare their argument conflicts and requirements to clap (conflicts_with, requires) and the explain --full refusals are gone; fix_evaluation_date keeps its --as-of with --apply refusal. fix.rs and reverify.rs: the code checks for those pairs are removed, the other usage checks are unchanged. check.rs: the --stdin-path with PATHS, --base or --actors check is removed, the --at checks stay. describe.rs: CODE_RULES is deleted, the requires-any and required-unless tables stay. explain_types.rs: refuse_full_with_type and refuse_full_alone are removed. waive.rs: --apply conflicts with --as-of. The tests assert the parser's cannot-be-used-with wording and a null next_action for explain --full. Each cited behavior is otherwise unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
