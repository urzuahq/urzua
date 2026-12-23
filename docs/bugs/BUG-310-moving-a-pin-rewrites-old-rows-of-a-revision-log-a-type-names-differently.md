---
Stable-Id: 01MAJFWMX6JJ62S5WP46JFE4H4
Status: Fixed
Found-in: 'the independent review of pull request 926, on a type whose `revision_log` declares its own marker'
Realized-by: code:rust/crates/urzua-core/src/fix/pin.rs#apply_replace@sha256:9b6a02961a20989d6c392ddd7a4e8596a3cf7a044305f5c66000232f758682a4, test:rust/crates/urzua-cli/tests/record_writes_integration.rs#a_moved_pin_leaves_the_rows_of_the_declared_log_and_moves_every_other_copy@sha256:d1894bc990ac57a402a7cc38cfa5c8b87472adb8c48ae69e3299b9e07cca7fd9
Implements:
---
# 310 — Moving a pin rewrites old rows of a revision log a type names differently

## What was wrong

`urzua fix --pin --replace` moves every copy of a pin in a record and must leave the revision log's rows as they were
written. It found the log by the words `**Revision log**`. On a type that names its log otherwise, by
`revision_log.marker` or `revision_log.heading`, the search never stopped, so an old row quoting the pin in full was
rewritten to the new locator and hash, and the run reported `applied`. A body line that mentions `**Revision log**`
had the opposite effect: a copy of the pin below it was left behind.

The rows urzua writes shorten the hash or split the locator from it, so only a row that quotes the pin as the header
does was changed.

## Why nothing caught it

Every test of `--replace` used the default log. The other parts of `fix` read the declared log; this loop did not.

## The fix

Every copy of the pin moves except those in the rows of the log the type declares, which the reader `urzua check` uses
finds, and in a table that follows the log with only blank lines between. Evidence below the log is moved too, which the old search never did on a type with the default marker.

## References

- `rust/crates/urzua-core/src/fix/pin.rs`, `apply_replace`.
- `MILE-167`: the revision log's identity is declared in configuration.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Fixed`, with its test in `Realized-by`. **Why:** the independent review of pull request 926 reproduced it on main and on that branch. | **structural** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: code:rust/crates/urzua-core/src/fix/pin.rs#apply_replace@sha256:db4c0d4a3cc9, test:rust/crates/urzua-cli/tests/record_writes_integration.rs#a_moved_pin_leaves_the_rows_of_the_declared_log_and_moves_every_copy_above_it@sha256:47cb5ed90f37 Reason: apply_replace stops at the declared log; the test fails on the previous search **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/record_writes_integration.rs#a_moved_pin_leaves_the_rows_of_the_declared_log_and_moves_every_other_copy@sha256:d1894bc990ac Reason: the test, renamed, also covers evidence below the log **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/fix/pin.rs#apply_replace` (lines 39-87) db4c0d4a3cc9 -> 9b6a02961a20. Reason: apply_replace skips only the declared log's own rows and moves every other copy; the log reader also returns its table's first line, and reads logs as before (BUG-310) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
