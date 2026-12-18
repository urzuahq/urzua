---
Stable-Id: 01M9V7SQ9HWZ0JF7XTC5RX0C4A
Status: Open
Found-in: 'CI run 49374248285 (the nightly `full` workflow, macOS, shard 2 of 3), 2026-12-14; the same failures on run 49143775579 (2026-12-13)'
Realized-by:
Implements:
---
# 286 — macOS: a non-UTF-8 file name cannot be created on APFS

## What was wrong

`a_file_name_that_is_not_utf8_never_matches` in `harness_post_command_integration` builds a fixture with `printf '\377'` in a file name. APFS refuses a name that is not valid UTF-8, so the command fails at `assert!(status.success())` on macOS.

## Why nothing caught it

The test is the only one that needs such a name, and it only ever ran on Linux filesystems that allow arbitrary bytes.

## References

- The test is `ignore`d on macOS with this bug's number. Open: it needs either a different way to exercise the same path on APFS or a decision that the case is Linux-only.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
