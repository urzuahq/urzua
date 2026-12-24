---
Stable-Id: 01MAJ4YCYP5PQMR2EYJYTRV5K9
Status: Fixed
Found-in: 'urzua 0.5.0, `urzua fix --apply` on a milestone whose evidence computes to `Done`'
Realized-by: test:rust/crates/urzua-cli/tests/record_writes_integration.rs#every_writer_keeps_a_comment_and_leaves_body_lines_that_look_like_fields@sha256:b45e7245f35aa419b246308d8d052ee046a4d1e7116b585e493897a2f91198b3
Implements:
---
# 307 — urzua fix edits a body line when the header Status has a comment after it

## What was wrong

With `Status: Planned # c` in the frontmatter and a line `Status: Planned` in the body, `urzua fix --apply` writes
`Status: Done` on the body line, leaves the header at `Planned`, adds a revision row and reports `applied`. The
header line does not match the stated value because of its comment, and the search goes on past the frontmatter.

The record then says one thing in its header and another in its log.

## Why nothing caught it

The tests of the status repair use header values with nothing after them. No step reads the record back after the
write to see that the header holds the new value.

## References

- `rust/crates/urzua-core/src/fix.rs`, `replace_field_value` and its caller: the line search.
- `urzua supersede` refuses the same record, because it reads its result back.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Open`. **Why:** found by the independent review of pull request 924. | **structural** |
> | 2026-12-23 | Set `Fixed`. Every command that writes a header field does it through one helper: on the field's own header line, with its comment kept, and read back before the write; a header it cannot place the edit in is refused. **Why:** the same search by field name was in `--rebaseline`, `--pin`, `reverify`, `--from-commit`, `supersede`, `migrate ids` and the approval receipt. | **structural** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/record_writes_integration.rs#every_writer_keeps_a_comment_and_leaves_body_lines_that_look_like_fields@sha256:b45e7245f35a Reason: Each test failed against main's binary and passes with the fix; it covers every command that writes into a record **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
