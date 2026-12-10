---
Stable-Id: 01M7FVWMDBGYQCMR35VG4QEDFT
Status: InProgress
Phase: '1'
Track: schema-governance
Blocked-on: null
---
# 234 — Record authoring values are read from configuration

## What

Move the hard-coded values of `new`, `waive`, `reverify` and `migrate` into configuration: the waiver draft heading, the title length cut, the retry count, the stale-lock age and the scan size.

The values still hard-coded in these commands, read from the code on 2026-12-10 (the audit of 2026-11-15 is not in this repository, so this list is what the code shows, not the audit's own ten):

- the widest zero-padding `new` and `migrate filenames` try when fitting a number to a declared identity pattern, `MAX_PADDING` (12), in `new_record.rs` and again in `migrate_filenames.rs`;
- the `Reason` placeholder `waive` writes when the type declares no `statuses.pending`, `DEFAULT_PENDING` (`Pending`), in `waive.rs`;
- the wait between two tries at the numbering lock (50 ms), between two reads of a fetch's progress (25 ms) and for a fetch's error text (1 s), in `new_refs.rs`;
- the explanatory note a `waive` draft carries in its header.

## Why

`ADR-101`'s amendment of 2026-11-15. the audit of 2026-11-15 found ten such values in the authoring commands.

## Done means

- Each value has a config key whose default is today's value; a configuration that declares none behaves as before, shown by a test. — evidence: code:rust/crates/urzua-core/src/config.rs#WaiveDecl@sha256:d31e6e06a76c37ba809a9f4d0566694c0e2c677786789b75b4bbe691deac2252, code:rust/crates/urzua-core/src/config.rs#MigrateDecl@sha256:1a518fa0e24f433856ce457e99f90a199c5b3c6fe2d668d593896e36829faa0a, code:rust/crates/urzua-core/src/config.rs#NewDecl@sha256:d78575c5fba52ce126c7decb59e4298d1ececa4e3f9ef5d848fcbe35153f5745, test:rust/crates/urzua-core/src/config.rs#a_config_declaring_no_authoring_value_reads_todays_values@sha256:791916556b224c0605e18b75566dda002ed9782fd1dd983c38aa71a458b25c96, test:rust/crates/urzua-cli/tests/waive_apply_integration.rs#a_config_declaring_no_waive_value_writes_the_findings_heading_and_the_full_title@sha256:8506b5231a03131bc3804abb8600e8c4dc169c73e76470c4a4741ae91af5874c, test:rust/crates/urzua-cli/tests/waive_apply_integration.rs#the_declared_findings_heading_and_title_cut_are_used@sha256:798f44097ddcb2ddc50a758e08c9b396ce238af40e1c6fe718b76123453caf3f, test:rust/crates/urzua-cli/tests/migrate_filenames_integration.rs#a_file_over_the_declared_scan_size_is_not_read_for_citations@sha256:a7166990bec7c99da01078e55a710f21ea498ca6d22704e56c56b6ad43dbdd6e, test:rust/crates/urzua-cli/tests/new_open_pr_integration.rs#an_empty_lock_older_than_the_declared_stale_age_is_taken_as_left_behind@sha256:389f8a43dcf7b4317654acf29a2455b999d0d80a2f0356fa9e50c2a4ae7522a2, test:rust/crates/urzua-cli/src/commands/waive.rs#a_run_stops_after_the_declared_number_of_retakes@sha256:b19951831ff76d34880deb2229e47b0b1e976fda7e3b7891508fa15551db46f0, test:rust/crates/urzua-core/src/config.rs#a_title_cut_beyond_the_file_name_ceiling_is_refused@sha256:dc1d4a8d68343daca0ac2432bf567b79c0afdc5dfd04b69b5681078c8754106f
- `SPEC-3` lists the authoring values that stay fixed as format invariants (the date format, the claim ref namespace, the wording `reverify` writes and parses back) with their reasons. — evidence: spec:docs/specs/SPEC-3-configuration.md
- The capability is exercised in urzua's own `.urzua/config.yaml` and corpus, and `urzua check` reports 0 unwaived findings.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-10 | Partly delivered. The keys `waive.title_max_chars`, `waive.retakes`, `waive.findings_heading`, `migrate.max_scanned_bytes` and `new.stale_lock_seconds` exist with today's values as defaults, tested, and `SPEC-3` lists the date format, the `refs/urzua/pr` namespace and the wording `reverify` writes and parses back as format invariants. **Remains:** the third item, declaring the keys in urzua's own `.urzua/config.yaml` and checking the corpus with 0 unwaived findings, which is a protected path that can land only after a release reads the keys; and the values listed in `What` as still hard-coded, which the first change did not move. **Why:** `ADR-101` amendment of 2026-11-15; the work was built to the five values the record names. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 8 locators pinned, 0 file-level, 8 scoped. Evidence: code:rust/crates/urzua-core/src/config.rs#WaiveDecl@sha256:d31e6e06a76c, code:rust/crates/urzua-core/src/config.rs#MigrateDecl@sha256:1a518fa0e24f, code:rust/crates/urzua-core/src/config.rs#NewDecl@sha256:d78575c5fba5, test:rust/crates/urzua-core/src/config.rs#a_config_declaring_no_authoring_value_reads_todays_values@sha256:791916556b22, test:rust/crates/urzua-cli/tests/waive_apply_integration.rs#a_config_declaring_no_waive_value_writes_the_findings_heading_and_the_full_title@sha256:8506b5231a03, test:rust/crates/urzua-cli/tests/waive_apply_integration.rs#the_declared_findings_heading_and_title_cut_are_used@sha256:798f44097ddc, test:rust/crates/urzua-cli/tests/migrate_filenames_integration.rs#a_file_over_the_declared_scan_size_is_not_read_for_citations@sha256:a7166990bec7, test:rust/crates/urzua-cli/tests/new_open_pr_integration.rs#an_empty_lock_older_than_the_declared_stale_age_is_taken_as_left_behind@sha256:389f8a43dcf7 Reason: Pinned the config types, their tests and SPEC-3 as evidence for the first two Done means items. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 3 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: test:rust/crates/urzua-cli/src/commands/waive.rs#a_run_stops_after_the_declared_number_of_retakes@sha256:2471c7abc0b4, test:rust/crates/urzua-core/src/config.rs#a_title_cut_beyond_the_file_name_ceiling_is_refused@sha256:dc1d4a8d6834 Reason: the retakes test fails a write of every attempt and counts the tries for retakes 0, 1, 3 and the default; the ceiling test refuses a title cut of 201 and accepts 200 **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs#a_run_stops_after_the_declared_number_of_retakes` (lines 884-901) 2471c7abc0b4 -> b19951831ff7. Reason: cargo fmt reformatted waive.rs after the previous pin; no behaviour change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
