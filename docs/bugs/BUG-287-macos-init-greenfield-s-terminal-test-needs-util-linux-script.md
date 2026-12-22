---
Stable-Id: 01M9V7SS4QVJJTK51JP5E2K7D2
Status: Open
Found-in: 'CI run 49374248285 (the nightly `full` workflow, macOS, shard 2 of 3), 2026-12-14; the same failures on run 49143775579 (2026-12-13)'
Realized-by:
Implements:
---
# 287 — macOS: init_greenfield's terminal test needs util-linux script

## What was wrong

`init_prints_the_same_report_with_and_without_a_terminal` in `init_greenfield_integration` runs the binary under util-linux `script -c`. The BSD `script` on macOS takes different arguments, so the output file is never written and the test panics at `read_to_string` with `NotFound`.

## Why nothing caught it

The test's own expect message says `script` (util-linux) is needed; nothing made that a platform condition.

## References

- The test is `ignore`d on macOS with this bug's number. Open: a pseudo-terminal needs a portable driver (a small Rust pty helper or the BSD argument form).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
