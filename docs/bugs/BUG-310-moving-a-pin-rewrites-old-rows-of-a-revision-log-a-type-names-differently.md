---
Stable-Id: 01MAJFWMX6JJ62S5WP46JFE4H4
Status: Fixed
Found-in: 'the independent review of pull request 926, on a type whose `revision_log` declares its own marker'
Realized-by: code:rust/crates/urzua-core/src/fix/pin.rs#apply_replace@sha256:db4c0d4a3cc9e0fcf7ffd86a47581a90538552038c9b310a0359abe5c29a12bf, test:rust/crates/urzua-cli/tests/record_writes_integration.rs#a_moved_pin_leaves_the_rows_of_the_declared_log_and_moves_every_copy_above_it@sha256:47cb5ed90f37ae1018419f20c3b68b809940c118783967ef7134b6476a7a4e25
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

It stops at the line that opens the log the type declares, found by the reader `urzua check` uses.

## References

- `rust/crates/urzua-core/src/fix/pin.rs`, `apply_replace`.
- `MILE-167`: the revision log's identity is declared in configuration.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Fixed`, with its test in `Realized-by`. **Why:** the independent review of pull request 926 reproduced it on main and on that branch. | **structural** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: code:rust/crates/urzua-core/src/fix/pin.rs#apply_replace@sha256:db4c0d4a3cc9, test:rust/crates/urzua-cli/tests/record_writes_integration.rs#a_moved_pin_leaves_the_rows_of_the_declared_log_and_moves_every_copy_above_it@sha256:47cb5ed90f37 Reason: apply_replace stops at the declared log; the test fails on the previous search **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
