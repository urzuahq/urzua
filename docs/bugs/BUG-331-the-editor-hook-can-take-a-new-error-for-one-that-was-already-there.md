---
Stable-Id: 01MB4GH31C5J8T8AAYBKHPD9CC
Status: Fixed
Found-in: "0.5.5"
Realized-by: test:rust/crates/urzua-cli/tests/new_error_identity_integration.rs
Implements:
---
# 331 — The editor hook can take a new error for one that was already there

## What was wrong

The editor hook refuses an edit for the errors it brings in, and lets one through, with a warning, for errors that the
record on disk already has. It told the two apart by the rule and the message. Two different errors with one message
were taken for one, so the new one counted as old. Both cases below ran on 0.5.5, with the editor hook on and the record
failing the same rule already:

| On disk | The edit | The hook |
|---|---|---|
| a field fails `field.value-format`, and its value is over 60 characters | another bad value with the same first 60 characters | lets it through, "already failing on disk" |
| the same | a bad value that starts differently | refuses it |
| `citation.path-exists` fails for a cited path | the same missing path is cited a second time | lets it through |
| the same | another missing path is cited | refuses it |

The first comes from messages that cut a long value at 60 characters; `filename.title-consistency` cuts a title in the
same way. The second comes from a message without a place, and a comparison without a count. `urzua judge` and the
report after a command missed the same errors.

The fix found the opposite too: an old error was refused as new where its message names a line and the edit moved it (a
repeated heading, keys that differ by case, a revision-log row with too many cells, a locator in a checklist item, a
changed section of a decided record), and where one of several bad values in a field was fixed. And where one section of
a decided record was already changed on disk, a change to a second one was let through.

`urzua check` and the pull request check were not affected: they judge the record as it is.

**The fix.** A finding carries what it is about where its message does not say it in full, and equal findings are
counted (`introduced` in `rust/crates/urzua-core/src/report.rs`). `SPEC-24`, "Which findings are new", lists the rules.
Messages and JSON are unchanged.

**What stays.** Every rule that is not in that list is compared by its message, as before, only counted. So a message that
lists several things is new when one of them is fixed: the unresolved items of `status.delivery-agreement`, the values of
`field.value-not-declared`, the children of `status.children-agreement`, which names only the first few of them. An item
or a row that keeps its error while its text is edited reads as a new error, and so does a changed section of a decided
record that is only partly put back. The report after a command does not judge the text of a decided record. Where the
log on disk already ends early, a missing accepted row can come back reworded or in another order with only a warning; the
pull request check still refuses it. An edit that removes one error and adds an equal one elsewhere in the record reads
as a move.

## Why nothing caught it

The tests of the comparison change a short value for another short one, so the messages differ. No test had two errors
with one message, and none moved an error whose message names a line.

## References

- The tests in `Realized-by`, and the acceptance case
  `a-value-that-differs-after-its-sixtieth-character-is-a-new-error`.
- `SPEC-24`, "Which findings are new"; `ADR-78`, amendment of 2026-12-31.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-30 | Filed `Open`. **Why:** found while building the change that marks a record's text in a refusal; both cases reproduced on 0.5.5. The pull request check still reports these errors, so the fix waits for the next work on this code. | **structural** |
> | 2026-12-31 | `Fixed`, with its tests in `Realized-by`; the text says what the fix covers, that `judge` and the report after a command had the fault too, and what stays. **Why:** the tests fail with the old comparison and pass with the fix. | **substantive** |
> | 2026-12-31 | "What stays" says exactly what is still compared by message, and what a reworded item or a half-restored passage reads as. **Why:** review found that the first fix let through words moved within a decided section and an error traded from one item to another; both are fixed with tests that fail on it. | **substantive** |
> | 2026-12-31 | "What stays" says that a section of a decided record is put back whole, and that the report after a command does not judge that text. **Why:** review found that a half-restored sentence could say what neither text said, and that adding a log row was refused where the last accepted one had been changed; both are fixed with tests. | **substantive** |
