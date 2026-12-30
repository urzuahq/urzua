---
Stable-Id: 01MB4GH31C5J8T8AAYBKHPD9CC
Status: Open
Found-in: "0.5.5"
Realized-by:
Implements:
---
# 331 — The editor hook can take a new error for one that was already there

## What was wrong

The editor hook refuses an edit for the errors it brings in, and lets one through, with a warning, for errors that the
record on disk already has. It tells the two apart by the rule and the message (`key` in
`rust/crates/urzua-cli/src/harness/run.rs`). Two different errors with one message are taken for one, so the new one
counts as old. Both cases below ran on 0.5.5, with the editor hook on and the record failing the same rule already:

| On disk | The edit | The hook |
|---|---|---|
| a field fails `field.value-format`, and its value is over 60 characters | another bad value with the same first 60 characters | lets it through, "already failing on disk" |
| the same | a bad value that starts differently | refuses it |
| `citation.path-exists` fails for a cited path | the same missing path is cited a second time | lets it through |
| the same | another missing path is cited | refuses it |

The first comes from messages that cut a long value at 60 characters. The second comes from a message without a place,
and a comparison without a count.

`urzua check` and the pull request check are not affected: they judge the record as it is. The report after a command
compares by the same key (`post_command.rs`) and is likely to miss the same errors; that was not tested.

## Why nothing caught it

The tests of the comparison change a short value for another short one, so the messages differ. No test has two errors
with one message.

## References

- `rust/crates/urzua-cli/src/harness/run.rs`: `key` and `split_introduced`.
- A way out: compare by the rule, the record, the field and the whole value, and count equal ones, instead of comparing
  the text a person reads.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-30 | Filed `Open`. **Why:** found while building the change that marks a record's text in a refusal; both cases reproduced on 0.5.5. The pull request check still reports these errors, so the fix waits for the next work on this code. | **structural** |
