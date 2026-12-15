---
Stable-Id: 01M9H9ZQ0A695SQZRECTWM50KH
Status: Planned
Phase: '1'
Track: accountability-identity
Implements: null
Blocked-on:
Priority: P2
---
# 423 — Decide whether a link to a non-record file beneath a recursive or folder-layout type's directory should block

## What

Decide whether `identity.record-symlink-escapes` should keep blocking a tracked link to a file that is not a record
(a data file, an image) when the link sits beneath the directory of a type declared `recursive` or `layout: folder`,
and record the answer in `SPEC-2` and the rule's description. Today every tracked link there blocks, whatever it points
to (`MILE-236`), and the finding says whether the target is a folder or a file.

## Why

The independent review of pull request 836 at 27e19010 (2026-12-11, its finding 3) noted that the refusal blocks a
link to a non-record file beneath such a directory, though no record is read through it. Blocking fails closed: a link
whose target is a file today can point to a folder of records after a later edit to the link alone, and a type that
walks beneath its directories reads whatever folder sits there. Allowing file links would need the rule to tell a
file target from a folder target at every commit a gate judges, including a checkout that holds the link as a plain
file. The maintainer has not decided which way it goes; until then it blocks.

## Done means

- `SPEC-2` states whether a tracked link to a non-record file beneath a `recursive` or `layout: folder` type's directory blocks, with the maintainer's decision quoted, and a test in `rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs` asserts that behavior.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-11 | Initial record, `Status: Planned`. **Why:** filed from finding 3 of the independent review of pull request 836 at 27e19010; the refusal keeps blocking (fail closed) until the maintainer decides. | **structural** |
