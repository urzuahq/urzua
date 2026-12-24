---
Stable-Id: 01MAM9FN8F1DQE1S1BV29QZFG5
Status: Fixed
Found-in: "the fourth review of pull request 928; also in 0.5.1"
Realized-by: test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_change_that_adds_an_attribute_to_a_file_the_run_reads_is_refused@sha256:8789e0b6737fe32d5c334e6f955c35fd4cfb86727aed305463a079cfa09e2e9c, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_file_that_leaves_an_attribute_is_judged_from_what_the_base_showed@sha256:7d982563ca64539bc8da3723935dedef8f0311615adfb6924c79fb9fac7a9575, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#an_attribute_on_a_gated_path_is_a_change_of_that_path@sha256:684945b1f593ae5a25cab567445440ba843a814000d6ab82e74fbeca39c39697, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#line_endings_edits_and_files_nobody_reads_are_judged_as_before@sha256:889c85f61adef66bd9bb78c22baccf00b30750473ef80f06af5fabfbf87a287f, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#evidence_under_a_filter_driver_keeps_its_pin_and_other_attributes_are_refused@sha256:40bcf7a432b94217d431294228ef57b9273983a0f3df3ade807a4e5a50fe52c9
Implements:
---
# 319 — A check against a base reads the checkout where a git attribute makes it differ from the commit

## What was wrong

A `check --base` run judges a change by the files in the checkout. A git attribute (`working-tree-encoding`, `ident`, a
`filter` driver) can make a checked-out file hold other content than its commit, and git still calls it unmodified.
urzua then judged content that nobody committed.

**The fix.** When the run ends, every file it read from the checkout is compared with the commit. One that differs
though nobody edited it makes the run `not-run` (exit 2), naming the file and its attributes. The reads are noted where
they are made, in the one crate that reads files, so no rule can be missed. A change of attributes counts as a change
of the files whose checkout it alters, and such a file is compared with what the base's checkout showed.

Line endings do not count, an uncommitted edit is judged as before, and a file nobody read is not compared. Evidence
under a filter driver of which only the whole file's hash is taken, as with LFS, keeps working: the pin holds the hash
of what the driver gives.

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
