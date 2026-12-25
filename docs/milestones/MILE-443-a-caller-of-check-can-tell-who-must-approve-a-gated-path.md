---
Stable-Id: 01MAMX41EVHQ845EDPE7RQ92BE
Status: Done
Phase: '1'
Track: integrations
Priority: P2
Implements:
Blocked-on:
---
# 443 — A caller of check can tell who must approve a gated path

## What

A `diff.decider-required` finding of `urzua check --base` says who must approve the change, as data: the decider
group, its logins, and the commit the `authority` table was read from. It is the object `urzua judge` prints on
`status.decider-group-needed`.

## Why

A program that asks the right person needs the group, its logins and the commit they were read from.
`status.decider-group-needed` gives them for a status move only. For a changed path under a gate, a deletion or a departure
from a gated status, the message names the group and nothing gives the logins. The caller had to parse a sentence and
read the configuration itself, and could read another table than the one the check used.

## Done means

- Every kind of `diff.decider-required` finding on a `--base` run (a path, a status move, a departure, a deletion, a new record) carries `needs` with `group`, `logins` and `resolved_at`, with and without `--actors`, from the table it was judged by. — evidence: code:rust/crates/urzua-core/src/report.rs#Needs@sha256:b87f2d57a85e3873559651384fd5d52f0710a462abad592119c8df7f764e32a2, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#every_kind_of_finding_names_the_table_it_was_judged_by@sha256:1c260fe673eee837533874437ad02ca820f465406830f3ef18e131868d4ab902
- Under `decider_table: both` each of a gate's two findings names its own table's commit, and a path under two gates gives a finding for each group. — evidence: test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#under_both_each_finding_names_its_own_tables_commit@sha256:68e81f2abb491c169387e0e341dd1b0b496ec520e0a0f3b2a7bdaa9352f9c266, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_path_under_two_gates_gives_a_finding_for_each_group@sha256:18099e839367b2109c80850a5b6818f9689136797bf3fd04ef09c80452aaf8b1
- A finding names no commit it does not know: there is no `needs` for a table with an uncommitted edit, one in a file no commit holds, or one the repository only links to, and the base's commit is not named for a table that could not be read there. — evidence: test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_head_table_with_an_uncommitted_edit_names_no_commit@sha256:fef2eee25ad878c3936ec77ee2b370e44cae5667143a5abf416a6b86051623c0, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_configuration_no_commit_holds_names_no_commit@sha256:f9632e427dd6cca7ae34ce40290f45b3e0c5c326c788751a51bc52216a36d524, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_configuration_the_repository_only_links_to_names_no_commit@sha256:382c580bc98ad45f7b4df995a231800745a5fdc6fb47d9fefb914e447bff8eac, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_base_table_that_cannot_be_read_is_not_named@sha256:51c843542a3ade95a7e1aa10636e4b9b0f281c39df1dbd0e8a258993b7853f4f, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_link_nobody_committed_does_not_lead_to_the_heads_table@sha256:8f8d751148669732c8e73d54c8fcb23ca2d11e1f47566d6f69854639e282700b
- `urzua judge` prints what it printed: the same object on `status.decider-group-needed`. — evidence: test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#judge_prints_the_same_object_on_its_own_rule@sha256:7b5b34a1b3a2cf45d4af5e02c415fdc55e72d3a8d423e2db4f5ff9831bf6224e

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Initial record, filed `Done` in the pull request that delivers it. **Why:** a program that calls `check` had to parse the message to learn who must approve a gated path. | **structural** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 9 locators pinned, 0 file-level, 9 scoped. Evidence: code:rust/crates/urzua-core/src/report.rs#Needs@sha256:b87f2d57a85e, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#every_kind_of_finding_names_the_table_it_was_judged_by@sha256:1c260fe673ee, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#under_both_each_finding_names_its_own_tables_commit@sha256:68e81f2abb49, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_path_under_two_gates_gives_a_finding_for_each_group@sha256:18099e839367, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_head_table_with_an_uncommitted_edit_names_no_commit@sha256:fef2eee25ad8, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_configuration_no_commit_holds_names_no_commit@sha256:f9632e427dd6, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_configuration_the_repository_only_links_to_names_no_commit@sha256:382c580bc98a, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_base_table_that_cannot_be_read_is_not_named@sha256:51c843542a3a, test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#judge_prints_the_same_object_on_its_own_rule@sha256:7b5b34a1b3a2 Reason: each test was seen failing: all but the judge test on urzua 0.5.2, which prints no needs in check, and the judge test with the object taken out; all pass on this change **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-25 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/decider_needs_integration.rs#a_link_nobody_committed_does_not_lead_to_the_heads_table@sha256:8f8d75114866 Reason: each of these tests failed on the build before this change and passes on it (the review of pull request 936) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
