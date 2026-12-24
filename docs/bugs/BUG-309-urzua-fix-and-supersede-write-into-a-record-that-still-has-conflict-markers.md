---
Stable-Id: 01MAJ4YJJDP05WYTG0CQC98ATR
Status: Fixed
Found-in: '`urzua supersede --apply` and `urzua fix --apply --ids` on a record with conflict markers in its revision log'
Realized-by: test:rust/crates/urzua-cli/tests/record_writes_integration.rs#no_writer_writes_into_an_unmerged_record_and_each_names_fix_conflicts@sha256:2272c7885d6ba0ccab39e0e21214df110ec165e12ad9ab56fb8e4af3110ffd0c
Implements:
---
# 309 — urzua fix and supersede write into a record that still has conflict markers

## What was wrong

Both commands write into a record a merge left unmerged, when its header still reads. The revision row lands above the
`<<<<<<<` line, out of date order, and the report says `applied` with no notice. `urzua check` does warn about the
unmerged record.

## Why nothing caught it

The tests of unmerged records cover `check`, and `fix --conflicts` which resolves them, not the commands that write to
a record for another reason.

## References

- `urzua fix --conflicts`: resolves such records first.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Open`. **Why:** found by the independent review of pull request 924. | **structural** |
> | 2026-12-23 | Set `Fixed`. Every command that writes into a record refuses one with conflict markers and names `urzua fix --conflicts`. **Why:** the row landed outside the conflict, out of date order, with nothing said. | **structural** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/record_writes_integration.rs#no_writer_writes_into_an_unmerged_record_and_each_names_fix_conflicts@sha256:2272c7885d6b Reason: Each test failed against main's binary and passes with the fix; it covers every command that writes into a record **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
