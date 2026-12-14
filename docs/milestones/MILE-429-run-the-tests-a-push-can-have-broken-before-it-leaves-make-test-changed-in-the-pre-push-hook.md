---
Stable-Id: 01M9V7YMS617EJ05C6X68XR0X6
Status: Planned
Phase: '1'
Track: governance-process
Implements: ADR-71
Blocked-on:
---
# 429 — Run the tests a push can have broken before it leaves (make test-changed in the pre-push hook)

## What

`make test-changed` (`scripts/test-changed.sh`) runs, before a push leaves, the unit tests (`--lib --bins`) of the workspace crates the push changed and of the crates that depend on them, the integration test files the push itself changed, the repo-wide guard `fn_length_ratchet` when Rust changed, and the release invariants when the paths they read changed. Every other test stays in CI, and the run says so. A push that changes only records or docs runs no tests. `URZUA_PREPUSH_TESTS=skip` skips it and says so. The pre-push hook calls it after fmt, clippy and `urzua check`.

## Why

Two red results on 2026-12-14 were reachable before the push: a 0.6 s guard test (`fn_length_ratchet`) failed PR 854 because the hook runs no tests, and the nightly macOS run failed on test helpers no one runs locally. ADR-71 keeps CI as the guarantee and wants the same gate earlier; this moves the cheap part of it to the push.

## Done means

- `scripts/test-changed.sh --dry-run` over a records-only file list prints that no tests ran, and over a file in one crate prints each affected crate's unit-test call (`--lib --bins`), a changed integration file by name, and the guard (`make test-changed-script-test`).
- `URZUA_PREPUSH_TESTS=skip make test-changed` prints that no tests ran and exits 0.
- `.git-hooks/pre-push` calls `make test-changed`. This is a protected path; the maintainer applies it from the patch, so this item is not delivered by the pull request that adds the script.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
