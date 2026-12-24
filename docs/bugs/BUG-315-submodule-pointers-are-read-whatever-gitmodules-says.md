---
Stable-Id: 01MAKVDXWTA5D4AQQMXDAHPQTN
Status: Fixed
Found-in: "main at eebbc70a3"
Realized-by: test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_gated_submodule_pointer_needs_its_decider_however_the_submodule_is_shown@sha256:e5e7893450503d170a3a0bcff52e1f72d8d854b864d5d38faabf814c6342ea0b, test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_configuration_in_a_submodule_is_the_bases_only_while_the_pointer_is@sha256:6a996c0d2a32aab4cdb670871667af04f905c26e81acc799fe4dad04f0c00814, test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#the_post_command_report_names_a_committed_submodule_pointer@sha256:2b1c43f257ca98c514c55ef9e090714e8876537661023609ed2d9d1576bf5212, test:rust/crates/urzua-io/src/lib.rs#a_moved_submodule_pointer_is_in_every_listing@sha256:04c5b8aead3f7f29deaf09ae28bf3976fae05de635426e4de54d658e80469cfa, test:rust/crates/urzua-cli/tests/lifecycle_commands_integration.rs#amend_compares_the_record_as_text_whatever_git_is_told_about_showing_it@sha256:517e770995ebbcdeff8f8d89ef722c9e184cbff54df52555b20fe021915f1d53, test:rust/crates/urzua-io/src/lib.rs#every_kind_of_entry_is_a_change_whatever_the_settings@sha256:150e75211bab04e603c98dcdf5f154df40b77bfffb22cac2cb929329e9a942cf
Implements:
---
# 315 — Submodule pointers are read whatever .gitmodules says

## What was wrong

A submodule's pointer is this repository's own, and a change to it is a changed path. urzua took its lists of changed
paths from git with the repository's settings for showing submodules applied, so the lists could differ with them.

**The fix.** What is committed is listed by comparing the two commits' trees, entry by entry, with git's plumbing
(`git diff-tree --raw`): a file, its executable bit, a link, a submodule's pointer, and one kind of entry for another.
Nothing the repository says about showing a difference takes one out. Edits not yet committed are listed beside it as
before, and one that puts an old entry back counts only byte for byte. An unchanged way to a file is one whose entries
have the same mode and object id in both trees. The other settings that alter what urzua reads are pinned on the
command line: replace refs, `diff.relative`, `diff.renames`, `diff.orderFile`, `diff.external`, `core.fsmonitor`,
`core.quotePath`, `blame.ignoreRevsFile`, and, for the amendment check, the `-diff` and `diff=` attributes, colour and
hunk context.

## Why nothing caught it

No fixture had a submodule, and every fixture ran with git's own defaults.

## References

- The tests named in `Realized-by`: each listing, the path gate, the configuration, the post-command report and the
  amendment check, under each setting.
- Acceptance case `a-submodule-pointer-under-a-gated-path-is-judged-however-it-is-shown`.
- `BUG-312` reads the base's configuration by the same list.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed with its fix. | structural |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 5 locators pinned, 0 file-level, 5 scoped. Evidence: test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_gated_submodule_pointer_needs_its_decider_however_the_submodule_is_shown@sha256:e5e789345050, test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_configuration_in_a_submodule_is_the_bases_only_while_the_pointer_is@sha256:6a996c0d2a32, test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#the_post_command_report_names_a_committed_submodule_pointer@sha256:e4001f878191, test:rust/crates/urzua-io/src/lib.rs#a_moved_submodule_pointer_is_in_every_listing@sha256:04c5b8aead3f, test:rust/crates/urzua-cli/tests/lifecycle_commands_integration.rs#amend_compares_the_record_as_text_whatever_git_is_told_about_showing_it@sha256:517e770995eb Reason: each test failed on the engine before the fix and passes on it, under each place git reads the settings from **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-io/src/lib.rs#every_kind_of_entry_is_a_change_whatever_the_settings@sha256:150e75211bab Reason: it lists every kind of entry under each setting, and fails when the listings drop their submodule option **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#the_post_command_report_names_a_committed_submodule_pointer` (lines 159-186) e4001f878191 -> 2b1c43f257ca. Reason: the post-command test uses a submodule that is not checked out, so only the list of what was committed can name it; it fails on the engine before the fix, which it did not before (BUG-315). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
