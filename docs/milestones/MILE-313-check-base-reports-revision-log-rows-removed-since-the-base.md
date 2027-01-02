---
Stable-Id: 01M7K8KEH2X3S1MCMZN0ZMR1W4
Status: Done
Phase: '1'
Track: accountability-identity
Blocked-on: null
Priority: P2
---
# 313 — check --base reports revision-log rows removed since the base

## What

Add a diff rule that reports, under `check --base`, every revision-log row a record had at the base that is absent at the head.

## Why

A revision log is the record's history, and nothing compares it between base and head. A review on 2026-11-16 showed a log holding a substantive row deleted by hand on a branch, the record renamed, and a tool-written log created in its place, with `check --base` clean. Refusing in the write commands is best effort; only a rule that compares the two sides is a guarantee.

## Done means

- Under `check --base`, a record whose log at the base has a row that is not present at the head produces a finding naming the row by its declared columns, shown by a test. — evidence: test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_merge_that_keeps_one_side_reports_the_row_it_dropped@sha256:c6524997a57b127c1ee5ca4b104c6129a5db38e2feca966a3a68cfc13b7704ef, code:rust/crates/urzua-core/src/rules/row_removed.rs#revision_log_row_removed@sha256:8f782c3531368fcd6db842a317de2fddb98f0e0f9d1661565c750c4f929abe2c
- The record is matched across a rename and across deletion and re-creation at a new path by the identity the configuration declares, shown by a test of each. — evidence: test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_renamed_record_is_matched_by_its_identity@sha256:4ebf44742d2f3a24fabd301371ba5b4f93fcaa32a7c9874a6ad9e09e43c77bcf, test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_record_deleted_and_created_again_under_another_number_is_matched_by_its_stable_id@sha256:5a975ad1194d60b0e42053cc22a0d410e85ba128527a39a1c985f74739a4e5c9
- A log section removed entirely is reported once for the section, not once per row, shown by a test. — evidence: test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_log_removed_whole_is_one_finding@sha256:7704ad6a61ac031584abec3d2f41449c12c2ff0015c9ed5dc348930451265e3b
- The rule is on by default at error, can be suppressed by the ordinary suppression record, and knows no record type: it reads only the configured log shape. — evidence: test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_waiver_excuses_it_and_a_deleted_record_is_not_judged@sha256:d38543a632e053ef7d12fc6f5cffc3e755e69fca1c9ba1eae59b76baf15f4c94, test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_log_declared_otherwise_since_the_base_is_compared_by_its_columns@sha256:22d3860bc92475f5506f1d017a763ec0c5492ef7900fdec7fc83d75bbfc09b0c

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-16 | Initial record, `Status: Planned`. **Why:** Found on 2026-11-16 by an independent review of a pull request; the maintainer said that day that friction and gaps met while using the tool are improvement points to file and fix. | **structural** |
> | 2027-01-02 | Delivered as the default-on rule `revision-log.row-removed`, with evidence on every item, `Status: Done`. A row edited in place counts as removed, and each copy of a repeated row counts; `SPEC-2` lists what is the same row and what is not judged. Run over the 240 commits of `main` before this change, it names one record: `MILE-194` lost a copy of a row in commit `5bf820c94`. On the merges of pull request 963 it names the two rows that merge dropped. **Why:** the pull request that adds the rule. | **structural** |
> | 2027-01-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 7 locators pinned, 0 file-level, 7 scoped. Evidence: test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_merge_that_keeps_one_side_reports_the_row_it_dropped@sha256:c6524997a57b, code:rust/crates/urzua-core/src/rules/row_removed.rs#revision_log_row_removed@sha256:8f782c353136, test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_renamed_record_is_matched_by_its_identity@sha256:4ebf44742d2f, test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_record_deleted_and_created_again_under_another_number_is_matched_by_its_stable_id@sha256:5a975ad1194d, test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_log_removed_whole_is_one_finding@sha256:7704ad6a61ac, test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_waiver_excuses_it_and_a_deleted_record_is_not_judged@sha256:d38543a632e0, test:rust/crates/urzua-cli/tests/row_removed_integration.rs#a_log_declared_otherwise_since_the_base_is_compared_by_its_columns@sha256:22d3860bc924 Reason: Pinned the rule and the test that shows each item; each test fails when the code it covers is broken. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
