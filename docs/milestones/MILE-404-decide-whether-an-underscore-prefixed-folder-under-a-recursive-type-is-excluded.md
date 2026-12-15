---
Stable-Id: 01M98DXH5ZJKQN8ABNRZ0K7TPW
Status: Planned
Phase: '1'
Track: engine-extensibility
Blocked-on: —
Priority: P2
---
# 404 — Decide whether an underscore-prefixed folder under a recursive type is excluded

## What

Decide whether a folder whose name starts with an underscore (`docs/adr/_drafts/`) beneath a directory declared `recursive` holds records, then build and document that answer.

## Why

A file whose name starts with an underscore is never a record (`is_governed_record_filename`, `rust/crates/urzua-core/src/record.rs`), so `_template.md` beside records is not read. `MILE-254` made a type's directories recursive, and only the file name is tested: `docs/adr/_drafts/ADR-9-x.md` is read as a record today. Whether an underscore folder should be skipped as its files are is a decision, not a correction, so it was filed from the independent review of #720 rather than built. Skill folders (`RFC-52`) are where nested layouts first matter.

## Done means

- The decision is recorded, in `SPEC-3`'s `recursive` entry or a record it cites, with the reason.
- A test in `rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs` shows a record in an underscore-prefixed folder under a recursive type read or skipped as decided.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`. **Why:** the independent review of #720 (`MILE-254`) asked whether `_drafts/` folders are excluded; the orchestrator asked for it to be filed, not built. | **structural** |
