---
Stable-Id: 01M9M2NK4WV3N94H1WCEFFS4JN
Status: Open
Found-in: 'independent review of MILE-342 (PR #832), reproduced against its head'
Realized-by:
Implements:
---
# 278 — fix --conflicts pins a text file left unmerged by merge=binary and calls it merged by hand

## What was wrong

`urzua fix --conflicts --apply` treats a pinned file git still lists as unmerged and whose working copy carries
no conflict marker as merged by hand. A text file under `merge=binary` (or `-merge`) is left unmerged with our
side's content and no markers, so nobody merged it, yet the command pins it and writes a merge row saying the
file was "merged by hand".

Reproduction (the `fix_conflicts_integration` fixture): put `src/a.rs merge=binary` in `.git/info/attributes`,
merge two branches that both edit the same line of `src/a.rs` and re-pin it, and run `urzua fix --conflicts
--apply`. `src/a.rs` stays unmerged holding HEAD's `3;`; the command exits 0 with `status: resolved`, reports
`merged_by_hand: true` with `merged` equal to `ours` (`f0ca5c3234a0`), and the row reads "the pinned file as
merged by hand in the working tree". Theirs' change is dropped without a word.

## Why nothing caught it

The "no markers" condition was read as "a person resolved it", which holds for git's text merge but not for a
binary merge, which writes no markers at all. No test merged a pinned file under `merge=binary` or `-merge`.

## References

- `MILE-342`, `SPEC-8` ("A pinned file git could not merge").
- `rust/crates/urzua-cli/src/commands/merge_pins.rs`, `verified_hash`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-12 | Initial record, `Status: Open`. **Why:** found by an independent review of `MILE-342` (PR #832) and reproduced on its head. | **structural** |
