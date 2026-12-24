---
Stable-Id: 01MAK7HWN8TDWHXX2ZSCDKTG4V
Status: Fixed
Found-in: "main at 6bd3efaaa; also in 0.5.0"
Realized-by: test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_configuration_named_from_outside_the_repository_is_judged_by_the_base@sha256:0308c0a73b4a6d470ef963088ef3191fef3e95f7ebc97efd7d54787cedd70c82, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_configuration_behind_a_link_the_repository_tracks_is_judged_by_the_base@sha256:406ead2d519a972a28b49b2c315dc0a8bf793dd62754a86a33f1e10a78966677, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_link_of_the_repository_to_a_file_outside_it_is_not_the_callers_own_file@sha256:7a71ef1e858c7bc6aabf4f03827ad387f7ac7baaa387ee1da8ce8628507c7deb, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_file_outside_the_repository_is_judged_and_the_report_says_who_vouches_for_it@sha256:747a47327eb43ff361206a28ce6d1f65e5c6617e17234fc64f49d77ded996c4a, test:rust/crates/urzua-cli/tests/config_symlink_integration.rs#a_base_table_that_cannot_be_read_refuses_the_run@sha256:9b240c7f4ae71ac63b6bae35e82e1de74079efdf9b55e8913c8c03fc87a6ccfa, test:rust/crates/urzua-cli/src/commands/judged_corpus/mod.rs#every_rule_judges_the_same_types_under_a_symlinked_temporary_directory@sha256:b816beb9277f3b6bc11ecdfdfb3bf93b2ff0e807b40f494aa24fe95498bb1051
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

**The fix.** One helper (`repo_path`) follows links until a path is in the repository and keeps the rest as
written, so a link inside the repository is still judged as itself. The configuration is read at the merge base
through the base's own links (`base_config`). A base table that is wanted and cannot be read refuses the run
with exit 2 instead of being replaced by the head's.

**What a caller has to guarantee.** A `--config` file outside the repository is still judged as given, because
this repository's own decider gate passes the base branch's configuration that way. urzua takes it as the
caller's only when no link inside the repository leads to it. The caller has to take that file from the base
branch and choose its path without help from the change (`SPEC-3`, "Reading the base's configuration").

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
