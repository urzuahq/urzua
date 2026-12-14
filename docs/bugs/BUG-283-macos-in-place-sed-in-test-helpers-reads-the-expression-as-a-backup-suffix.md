---
Stable-Id: 01M9V7SHJG08R1M0DW8CKVXR81
Status: Fixed
Found-in: 'CI run 49374248285 (the nightly `full` workflow, macOS, shard 2 of 3), 2026-12-14; the same failures on run 49143775579 (2026-12-13)'
Realized-by: test:rust/crates/urzua-cli/tests/portable_test_helpers_integration.rs#an_in_place_sed_edit_works_where_sed_reads_the_expression_as_a_backup_suffix@sha256:c674009586dfd11a592b8186f9dfaa693055798be6da5d611652f5f2a8ed0ea1
Implements:
---
# 283 — macOS: in-place sed in test helpers reads the expression as a backup suffix

## What was wrong

In `harness_hardening_integration`, `harness_post_command_integration`, `harness_review3_integration` and `harness_hook_parity_integration`, the fixture helpers run `sh -c` scripts that call `sed -i 'EXPR' FILE`. BSD `sed` (macOS) reads `EXPR` as the backup suffix and then fails with "invalid command code", so about 50 tests failed on macOS only, each at the helper's `assert!(status.success(), "{script}")`.

## Why nothing caught it

The nightly `full` workflow is the only job that runs on macOS, and it runs after merge, so a GNU-only flag in a test helper reached main unseen.

## References

- Fix: the four helpers call `common::sh_in`, which prefixes the script with a `sed` shell function that gives `sed -i EXPR FILE` one meaning under GNU and BSD `sed`. Test: `an_in_place_sed_edit_works_where_sed_reads_the_expression_as_a_backup_suffix` puts a BSD-like `sed` (one that refuses `-i EXPR`) first on PATH; it failed with the prelude emptied and passes with it. Not run on macOS itself.
- The fix was verified on Linux only (with a BSD-like `sed` stub); the next macOS nightly `full` run is the real check.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-14 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/portable_test_helpers_integration.rs#an_in_place_sed_edit_works_where_sed_reads_the_expression_as_a_backup_suffix@sha256:c674009586df Reason: the test proves the fix named in the record **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-14 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
