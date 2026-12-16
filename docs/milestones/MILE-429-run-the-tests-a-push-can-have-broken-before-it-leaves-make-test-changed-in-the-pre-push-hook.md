---
Stable-Id: 01M9V7YMS617EJ05C6X68XR0X6
Status: Planned
Phase: '1'
Priority: P2
Track: governance-process
Implements: ADR-71
Blocked-on:
---
# 429 — Run the tests a push can have broken before it leaves (make test-changed in the pre-push hook)

## What

`make test-changed` (`scripts/test-changed.sh`) runs, before a push leaves, the unit tests (`--lib --bins`) of the workspace crates the push changed and of the crates that depend on them, the integration test files the push itself changed, the `fn_length_ratchet` guard when Rust or its ceilings file changed, and the release invariants when the paths they read changed. Every other test stays in CI, and the run says so. A push that changes only records or docs runs no tests; a selection that cannot be made falls back to the unit tests of every crate and the guards. `URZUA_PREPUSH_TESTS=skip` skips it and says so. Once the protected `.git-hooks/pre-push` change is applied, the hook calls it after fmt, clippy and `urzua check`, with the pushed commit read from the hook's stdin.

## Why

A 0.6 s guard test (`fn_length_ratchet`) failed PR 854 on 2026-12-14 because the pre-push hook runs no tests. ADR-71 keeps CI as the guarantee and wants the same gate earlier; this moves the cheap part of it to the push. It does not run the integration suite, so it would not have caught a platform-specific failure in a test it did not select.

## Done means

- `scripts/test-changed.sh --dry-run` over a records-only file list prints that no tests ran, and over a file in one crate prints each affected crate's unit-test call (`--lib --bins` where the crate has them), a changed integration file by name, and the guard (`make test-changed-script-test`).
- `URZUA_PREPUSH_TESTS=skip make test-changed` prints that no tests ran and exits 0.
- `.git-hooks/pre-push` calls `make test-changed`. This is a protected path; the maintainer applied it (cc3ebe6f7, from status-page todo 3839).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-16 | The maintainer applied the hook change (cc3ebe6f7, status-page todo 3839), so `.git-hooks/pre-push` now calls `make test-changed`. Status stays Planned: each Done means item still needs its own evidence, and no Realized-by is set until it is delivered. | **structural** |
