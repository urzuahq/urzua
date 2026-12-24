---
Stable-Id: 01MAK7HWN8TDWHXX2ZSCDKTG4V
Status: Fixed
Found-in: "main at 6bd3efaaa; also in 0.5.0"
Realized-by: test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_configuration_named_from_outside_the_repository_is_judged_by_the_base@sha256:0308c0a73b4a6d470ef963088ef3191fef3e95f7ebc97efd7d54787cedd70c82, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_configuration_behind_a_link_the_repository_tracks_is_judged_by_the_base@sha256:406ead2d519a972a28b49b2c315dc0a8bf793dd62754a86a33f1e10a78966677, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_of_the_repository_to_a_file_outside_it_is_not_the_callers_own_file@sha256:7a71ef1e858c7bc6aabf4f03827ad387f7ac7baaa387ee1da8ce8628507c7deb, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_file_outside_the_repository_is_judged_and_the_report_says_who_vouches_for_it@sha256:747a47327eb43ff361206a28ce6d1f65e5c6617e17234fc64f49d77ded996c4a, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_base_table_that_cannot_be_read_refuses_the_run@sha256:d1cb79736cf073c261f8ef253b4f2b7e023e8311c2e7a1b191bbf1abccd48217, test:rust/crates/urzua-cli/src/commands/judged_corpus/mod.rs#every_rule_judges_the_same_types_under_a_symlinked_temporary_directory@sha256:b816beb9277f3b6bc11ecdfdfb3bf93b2ff0e807b40f494aa24fe95498bb1051, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#no_change_to_the_checkout_makes_the_base_look_as_if_it_had_no_configuration@sha256:e968519c3db61ac2fabb83c377de2578a167f5dfd3d69365fa6911055900a4f8, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_configuration_the_base_has_nowhere_is_judged_by_the_bases_default_and_its_own@sha256:d98a67df682a8fab9732422b1588f7aa92bae068c577af542a5fea4f4c4f6f4b, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_working_directory_the_change_moved_refuses_a_relative_path@sha256:33a86b5abb71247ff7417fa3a79c4d40efa7f6d2ddade654c28b09467cbb168d, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_base_configuration_that_cannot_be_read_refuses_whatever_the_head_declares@sha256:5cf0aa937146fa0debc0bb5b39edb6d3de017738216eea67cb63bf8e9c9c1d15, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_agents_edit_is_refused_by_any_name_a_gated_path_has@sha256:6cc408aac684a2510d5a140c6e83e686234c86793410767bc5b70b53a4c61d39, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_unchanged_way_to_a_file_the_repository_does_not_hold_is_judged_by_that_file@sha256:046bfb5396de7b96fb085352f8a036cbaf3ffbac02a3c46e5a0e2f2bdf140e8c, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_at_a_path_the_base_did_not_have_does_not_refuse_a_relative_path@sha256:983e827834c26f52a40ee1a021bb3875c2ccaa9a35cc7e15864cf4255a14dbe8, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_moved_above_the_working_directory_refuses_a_relative_path@sha256:f69022e9ad5949f0897f7d9b77861d0b2c081b9e081f7c9aec88769ba58ae1c1, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_untouched_default_outside_the_repository_judges_a_configuration_the_base_lacks@sha256:4c6f7c3d58e960a0dcd65330c966cd87377b54b3fdf4f2c15a9e8197139cee8b, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_that_passes_a_moved_place_refuses_a_relative_path@sha256:bfd0fe922ed2dda09713ff3b41a19c06fbf9387326214cbdbf7f8d41638a8d5f, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_absolute_path_is_judged_where_a_moved_link_refuses_a_relative_one@sha256:6ecb601647bd949a9789d7794033659238fe4308723deb5ba1f799f997d90bc1, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_edit_whose_text_and_place_differ_is_not_judged_as_one_of_them@sha256:b0e9eff7486a9b719223249eb2cd66733506aaa7a9f3a6062568c4b19969ccc5
Implements:
---
# 312 — A configuration reached through a symbolic link is read as outside the repository, so the pull request's own table says who may decide

## What was wrong

High priority: it decides who may approve a change. `check --base` compared the configuration's path with the
repository root as text. The root is canonical and the path a caller gives need not be, so a configuration named
through a symbolic link (a symlinked parent of the checkout, a symlinked `TMPDIR`, a link to the file) was
"outside the repository", and its copy at the merge base was not read.

**What it gives away.** With a path through a symlink, who may decide is read from the pull request itself. A pull
request that adds its own author to the decider group and moves a record to `Accepted` is then judged by the
table it has just written, and passes, although the repository declares `authority.decider_table: base`. The
report said so in one warning notice and exited 0. No attacker is needed: a runner whose workspace is a link is
enough to switch the protection off for everybody.

Four more shapes of the same mistake:

- `status.decider-group-needed` examined nothing in the same runs, since it had no base table to read.
- A configuration the repository tracks as a link was read at the merge base as the link's own target text,
  which has no `authority`, so the base counted as having no table. A link to the directory that holds it
  counted as no file at all.
- A base table that exists and cannot be read or loaded was replaced by the head's, with a warning.
- Any other command given a path through a symlinked parent refused it or named it by its absolute path:
  `--stdin-path`, `fix`, `new --in`, `waive --path`, the configuration findings, and the agent hooks, which left
  such an edit to a record unjudged.

**The fix.** One helper (`repo_path`) follows links until a path is in the repository and gives every name it has
there: by its text, as the kernel walks it, and at the end of its links. The configuration is looked up in the merge
base's tree by the caller's own words (`base_config`), so no link in the checkout can send the question elsewhere; a
base that has nothing there is judged by its default configuration beside the head's. A base copy that is present
and cannot be read refuses the run with exit 2 instead of being replaced by the head's, unless it is a file the
repository only links to and the change leaves the way to it alone. A relative path is refused when the change moved a
link the base had onto a way to the directory urzua runs in. The agent hooks judge an edit by every name its path has
in the repository.

**What a caller has to guarantee.** A `--config` file outside the repository is still judged as given, because
this repository's own decider gate passes the base branch's configuration that way. urzua takes it as the
caller's only when no link inside the repository is on the way to it. The caller has to take that file from the base
branch and choose its path without help from the change, and give an absolute one (`SPEC-3`, "Reading the base's configuration").

## Why nothing caught it

Every fixture's temporary directory is resolved before a test uses it, so no test on Linux named a path through a
link; one unit test did not, and it failed only on macOS, where the temporary directory is a link. The fallback
to the head's table was tested as intended behaviour, so its notice read as a decision and not as a gap.

## References

- `rust/crates/urzua-cli/tests/config_symlink_integration.rs`: a pull request that adds its author to the
  group, through each spelling; the refusals; the file outside the repository.
- `every_rule_judges_the_same_types_under_a_symlinked_temporary_directory` in `commands/judged_corpus`: the
  macOS failure on Linux.
- Acceptance case `a-configuration-behind-a-link-is-read-at-the-base-by-the-group-rule`.
- `ADR-89`, amendment of 2026-11-09 (decider table), says an unreadable base falls back to the head table with a
  warning. Refusing changes that sentence; the amendment that records it is the maintainer's to decide.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed with its fix. | structural |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 6 locators pinned, 0 file-level, 6 scoped. Evidence: test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_configuration_named_from_outside_the_repository_is_judged_by_the_base@sha256:0308c0a73b4a, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_configuration_behind_a_link_the_repository_tracks_is_judged_by_the_base@sha256:406ead2d519a, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_of_the_repository_to_a_file_outside_it_is_not_the_callers_own_file@sha256:7a71ef1e858c, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_file_outside_the_repository_is_judged_and_the_report_says_who_vouches_for_it@sha256:747a47327eb4, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_base_table_that_cannot_be_read_refuses_the_run@sha256:9b240c7f4ae7, test:rust/crates/urzua-cli/src/commands/judged_corpus/mod.rs#every_rule_judges_the_same_types_under_a_symlinked_temporary_directory@sha256:b816beb9277f Reason: each test failed on the engine before the fix and passes on it: a pull request that adds its author to the group through a symlinked path, a tracked link, a link out of the repository, a file outside it, an unreadable base table, and the judged-types test under a symlinked temporary directory **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 5 locators pinned, 0 file-level, 5 scoped. Evidence: test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#no_change_to_the_checkout_makes_the_base_look_as_if_it_had_no_configuration@sha256:e968519c3db6, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_configuration_the_base_has_nowhere_is_judged_by_the_bases_default_and_its_own@sha256:d98a67df682a, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_working_directory_the_change_moved_refuses_a_relative_path@sha256:887ca07d3589, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_base_configuration_that_cannot_be_read_refuses_whatever_the_head_declares@sha256:5cf0aa937146, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_agents_edit_is_refused_by_any_name_a_gated_path_has@sha256:6cc408aac684 Reason: the tests of the security review's findings: a .. through a link the change controls, a moved or hidden configuration, a swapped working directory, a base copy that is present and unreadable, and every name of a gated path at the edit gate **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_unchanged_way_to_a_file_the_repository_does_not_hold_is_judged_by_that_file@sha256:046bfb5396de, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_at_a_path_the_base_did_not_have_does_not_refuse_a_relative_path@sha256:983e827834c2, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_moved_above_the_working_directory_refuses_a_relative_path@sha256:5b7bd92e7407 Reason: the tests of the second security review: an unchanged way to a file the repository only links to is judged, a link at a path the base did not have refuses nothing, and a link moved above the working directory refuses **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_working_directory_the_change_moved_refuses_a_relative_path` (lines 588-604) 887ca07d3589 -> 33a86b5abb71. Reason: the working-directory test expects the reworded refusal and its own fix; what it sets up is unchanged (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_untouched_default_outside_the_repository_judges_a_configuration_the_base_lacks@sha256:4c6f7c3d58e9, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_that_passes_a_moved_place_refuses_a_relative_path@sha256:bfd0fe922ed2, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_absolute_path_is_judged_where_a_moved_link_refuses_a_relative_one@sha256:6ecb601647bd Reason: the tests of the third security review: an untouched default outside the repository, a link that passes a moved place, and an absolute path where a relative one is refused **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#an_edit_whose_text_and_place_differ_is_not_judged_as_one_of_them@sha256:b0e9eff7486a Reason: an edit whose path says one place and writes another is judged as neither **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_base_table_that_cannot_be_read_refuses_the_run` (lines 335-369) 9b240c7f4ae7 -> d1cb79736cf0, `rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_moved_above_the_working_directory_refuses_a_relative_path` (lines 783-836) 5b7bd92e7407 -> f69022e9ad59. Reason: the tests expect the reworded refusals, and the dangling-link one stages the file it adds, and the submodule tests read the same settings; what they show is unchanged (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
