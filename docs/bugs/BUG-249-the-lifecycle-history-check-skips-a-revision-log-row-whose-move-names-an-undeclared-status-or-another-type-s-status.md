---
Stable-Id: 01M8SQ7KX4HSAC9178SWD9JCTK
Status: Open
Found-in: "CodeRabbit's review of the MILE-382 lifecycle conformance tests on pull request 685 (continued as 693): a post-cutoff row such as `Status: Open -> ZZZNotAStatus` never reaches conformance"
Realized-by:
---
# 249 — The lifecycle history check skips a revision-log row whose move names an undeclared status or another type's status

## What was wrong

`lifecycle_revision_log_history_conforms` in `rust/crates/urzua-cli/tests/lifecycle_conform.rs`
reads each record's revision log through `history`, whose move pattern matches a move only when both
endpoints are a status some type declares (the alternation is built from every declared value). A row
whose move names a status that no type declares, such as `Status: Open -> ZZZNotAStatus` dated after
the type's transitions cutoff, matches nothing, yields no move, and never fails the check. A row naming
another type's status is read as a move of this record and passed to the model, or likewise skipped
when only one side matches. The check passes over a history it did not examine.

## Why nothing caught it

The pattern was written to find moves among prose, and requiring a declared label at each end is
what keeps it from matching ordinary sentences. Deciding that an unrecognised endpoint is a failure
needs a rule for where a move's endpoints start and stop in a prose row, and a status can contain
spaces (the `bug` type's `Not a bug`), so "the next word" is not that rule. No planted test has a row
with an undeclared endpoint: `lifecycle_history_check_reports_planted_moves` plants only declared
statuses.

## References

- CodeRabbit, https://github.com/urzuahq/urzua/pull/685#discussion_r4751472870 (`lifecycle_conform.rs`, the `mv` pattern in `history`).
- `rust/crates/urzua-cli/tests/lifecycle_conform.rs`: `history`, `lifecycle_revision_log_history_conforms`,
  `lifecycle_history_check_reports_planted_moves`.
- `MILE-382`, the record-lifecycle model and its conformance tests; `SPEC-9` for `Not a bug`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** filed from CodeRabbit's review of `MILE-382` (pull request 685, continued as 693); the fix needs a rule for delimiting a move in a prose row before an undeclared endpoint can fail the check. | **structural** |
