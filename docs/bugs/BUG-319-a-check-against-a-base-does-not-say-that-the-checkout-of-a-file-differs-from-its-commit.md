---
Stable-Id: 01MAM9FN8F1DQE1S1BV29QZFG5
Status: Fixed
Found-in: "the fourth review of pull request 928"
Realized-by: test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_change_that_adds_an_attribute_to_a_file_the_run_reads_is_refused@sha256:8789e0b6737fe32d5c334e6f955c35fd4cfb86727aed305463a079cfa09e2e9c, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_file_that_leaves_an_attribute_is_judged_from_what_the_base_showed@sha256:7d982563ca64539bc8da3723935dedef8f0311615adfb6924c79fb9fac7a9575, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#an_attribute_on_a_gated_path_is_a_change_of_that_path@sha256:684945b1f593ae5a25cab567445440ba843a814000d6ab82e74fbeca39c39697, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#line_endings_edits_and_files_nobody_reads_are_judged_as_before@sha256:4f8c9107df7e1f7504653201827eb5b22ca57637669e9258adf7db552024c8c0, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#evidence_under_a_filter_driver_keeps_its_pin_and_other_attributes_are_refused@sha256:40bcf7a432b94217d431294228ef57b9273983a0f3df3ade807a4e5a50fe52c9, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#attributes_are_the_commits_own_whatever_kind_of_entry_holds_them@sha256:5565e70f6c76a55b453e0d3cc8bfa159db66d4587183fa54832ab8839a2dc651, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_file_is_compared_whatever_its_name_holds@sha256:50a3afa0054b36b2cfd081d6c95a953cb3b4981accf0f56110462dd1031adb17, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_pushed_run_refuses_whatever_the_commit_does_not_hold@sha256:dab1aff461bd9d3f37a652cad546ed1133734188fa5fbf9eeed58ca0cfcec27a, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#an_edit_git_is_told_not_to_see_is_refused_in_a_local_run@sha256:eaf82bf218750c8cc5f0263f684dafde67e638099a71102a14df59c2d4f6547a, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_checkout_moved_from_the_base_is_not_taken_for_an_edit@sha256:e0731ac4b99815414f62bdc624a1a5f013a48fe827a2c6329c30b6958cc1d563, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_committed_change_is_listed_whatever_its_checkout_holds@sha256:477b61ef0153ac2c41ddcb84862992ce66558b7299ccb1e26735ae139e296b5f, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#evidence_under_a_driver_and_another_attribute_is_refused@sha256:5b860d7d254e2f3886ea7f5fba71e230dcc4c4b62dc62eae7bb8713ca24f5c22, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#the_issue_snapshot_is_compared_too@sha256:24b9f08ae0b48a7e1d5e4257a59d261a6292e9aebd148c064ce30a00d0480995, test:rust/crates/urzua-io/src/as_committed.rs#a_file_the_commit_does_not_hold_cannot_be_compared@sha256:f3632fc2b881af2e32dd3c64a5b057b67417514453274547918b67b6aa746180, test:rust/crates/urzua-cli/tests/git_runner_integration.rs#the_check_path_reads_files_in_one_place@sha256:3b43fd571cfe5a31e191b4a59327ecf1acccecb27a04a9d4cd4da49f0ce65273
Implements:
---
# 319 — A check against a base does not say that the checkout of a file differs from its commit

## What was wrong

The checkout of a file can differ from its commit, and the run did not say so.

**The fix.** A `check --base` run that read a file whose checkout differs from its commit is refused (exit 2), naming the
file and the reason. The reads are noted where they are made, in the one crate `check` reads files through, and a test
fails on a read made another way. Line endings do not count, and a file nobody read is not compared.

A run given `--actors` or `--actors-expected` judges a pushed commit, so it refuses every difference, an uncommitted edit
included, and a file the commit does not hold. A local run judges an edit as before. Which of the two a difference is does
not rest on what the checkout says: git makes the checkout again from the commit alone, and it is compared with that.

Evidence under a filter driver and no other attribute, of which only the whole file's hash is taken, as with LFS, keeps
working: the pin holds the hash of what the driver gives.

## Why nothing caught it

Every fixture was checked out byte for byte as committed.

## References

- The tests named in `Realized-by`.
- Acceptance case `a-record-checked-out-as-other-than-its-commit-is-refused`.
- `SPEC-2`, "What is judged is what is committed".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed with its fix. | structural |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 5 locators pinned, 0 file-level, 5 scoped. Evidence: test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_change_that_adds_an_attribute_to_a_file_the_run_reads_is_refused@sha256:8789e0b6737f, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_file_that_leaves_an_attribute_is_judged_from_what_the_base_showed@sha256:7d982563ca64, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#an_attribute_on_a_gated_path_is_a_change_of_that_path@sha256:684945b1f593, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#line_endings_edits_and_files_nobody_reads_are_judged_as_before@sha256:889c85f61ade, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#evidence_under_a_filter_driver_keeps_its_pin_and_other_attributes_are_refused@sha256:40bcf7a432b9 Reason: four of the tests failed on the engine before the fix and pass on it; the fifth, line endings and uncommitted edits, passed before too and holds that they are still judged **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 9 locators pinned, 0 file-level, 9 scoped. Evidence: test:rust/crates/urzua-cli/tests/as_committed_integration.rs#attributes_are_the_commits_own_whatever_kind_of_entry_holds_them@sha256:5565e70f6c76, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_file_is_compared_whatever_its_name_holds@sha256:50a3afa0054b, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_pushed_run_refuses_whatever_the_commit_does_not_hold@sha256:dab1aff461bd, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#an_edit_git_is_told_not_to_see_is_refused_in_a_local_run@sha256:eaf82bf21875, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_checkout_moved_from_the_base_is_not_taken_for_an_edit@sha256:e0731ac4b998, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_committed_change_is_listed_whatever_its_checkout_holds@sha256:477b61ef0153, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#evidence_under_a_driver_and_another_attribute_is_refused@sha256:5b860d7d254e, test:rust/crates/urzua-io/src/as_committed.rs#a_file_the_commit_does_not_hold_cannot_be_compared@sha256:f3632fc2b881, test:rust/crates/urzua-cli/tests/git_runner_integration.rs#the_check_path_reads_files_in_one_place@sha256:3b43fd571cfe Reason: all but two of these failed on the engine before the change and pass on it: the test of hidden index bits passed before too and holds that rule, and the unit test of files the commit does not hold is of a function that engine did not have **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/as_committed_integration.rs#line_endings_edits_and_files_nobody_reads_are_judged_as_before` (lines 255-299) 889c85f61ade -> 4f8c9107df7e. Reason: the test now says an uncommitted edit is judged in a run without an actors file, where it had one, and covers core.autocrlf; line endings and unread files are asserted as before **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/as_committed_integration.rs#the_issue_snapshot_is_compared_too@sha256:24b9f08ae0b4 Reason: it failed on the engine before the change, which did not compare the issue snapshot, and passes on it **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
