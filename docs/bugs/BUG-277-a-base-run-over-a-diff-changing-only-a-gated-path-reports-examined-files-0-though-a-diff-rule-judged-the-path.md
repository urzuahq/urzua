---
Stable-Id: 01M9HH4WVY5P0YN2PY54NBYTWV
Status: Fixed
Found-in: a pull request that changes only a protected path, whose `check --base` report said examined.files 0
Realized-by: test:rust/crates/urzua-cli/tests/authority_integration.rs#a_diff_changing_only_a_gated_path_reports_the_path_as_examined@sha256:c2b2de7ed644e4a9fb2d5a46e5817191f8e51320a788e0b308d83b9f799622c0
Implements:
---
# 277 — A --base run over a diff changing only a gated path reports examined.files 0 though a diff rule judged the path

## What was wrong

On `urzua check --base <ref>` over a diff that changes no record, only a path an `authority` gate protects
(`.github/workflows/x.yml`, say), `diff.decider-required` runs and its `changed-path` population counts the
changed path as examined, yet the report said `files_examined: 0` and `examined: {files: 0}`, and its `scope`
notice said "nothing was examined". `status_and_examined` in `rust/crates/urzua-cli/src/commands/check.rs`
counted only the in-scope record files. A gate that reads `examined` (`ADR-106`: the shared units are files,
tests and packages) took the run for one that examined nothing and failed it as a no-op, so every pull request
changing only a protected path failed the records check even after a decider approved it: the no-silent-no-op
principle (`SPEC-1`) turned around, a check that ran reported as having run on nothing.

The fix counts every distinct file the run examined: the in-scope records loaded and the changed paths a
`changed-path` rule that ran judged, as a union, a record that is also a judged changed path once. A rule
carries the changed paths it judged in `RuleExecution::examined_paths`, filled by `census_paths`.
`records_read_by_any_rule` stays a count of records. `ADR-106` carries a dated amendment saying so.

## Why nothing caught it

`files_examined` was defined as "record files loaded" when every rule judged records. The diff rules added
a second kind of examined file, a changed path, and their populations reported it per rule, but nothing
asserted that the top-level count covered what the rules' populations said they examined. The decider tests
asserted findings and the rule's `status`, never `examined`.

## References

- `rust/crates/urzua-cli/tests/authority_integration.rs`: `a_diff_changing_only_a_gated_path_reports_the_path_as_examined`
  (`examined.files` 1 on a path-only diff, failing with 0 before the fix) and
  `a_diff_changing_a_gated_record_and_a_gated_path_counts_each_file_once` (the union, 2, failing with 1 before).
- `ADR-106` and its amendment of 2026-12-11; `SPEC-2`; `docs/reference/check.md`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-11 | Filed with the fix in the same pull request. | **structural** |
> | 2026-12-11 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/authority_integration.rs#a_diff_changing_only_a_gated_path_reports_the_path_as_examined@sha256:c2b2de7ed644 Reason: the test runs check --base over a diff changing only a gated path and asserts examined.files is 1 and equals files_examined **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-11 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
