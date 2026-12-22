---
Stable-Id: 01M9V7STYFJTAQG6JBW2B78K2E
Status: Open
Found-in: 'CI run 49374248285 (the nightly `full` workflow, macOS, shard 2 of 3), 2026-12-14; the same failures on run 49143775579 (2026-12-13)'
Realized-by:
Implements:
---
# 288 — macOS: a plain-file parent directory 'docs/' is judged not-run on Linux and findings-present on macOS

## What was wrong

`a_type_directory_git_records_as_a_symlink_but_checked_out_as_a_plain_file_is_refused` in `record_symlink_escape_integration`, case `parent-dir-plain`, runs `urzua check docs/` where `docs` is a plain file. It expects exit 2 and `not-run`; on macOS the report is `findings-present`. The cause is not found: it may be how `docs/` is resolved when `docs` is a regular file, or how the run is selected, and it was not reproduced without a Mac.

## Why nothing caught it

Only the macOS runner shows it.

## References

- The test is `ignore`d on macOS with this bug's number. Open until someone with a Mac reads the report the test prints.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
