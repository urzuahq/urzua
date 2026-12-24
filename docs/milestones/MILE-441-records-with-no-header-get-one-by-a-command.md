---
Stable-Id: 01MAM6B02WD5BQ5J6DKEBMEWTB
Status: Planned
Phase: '1'
Track: discoverability
Priority: P2
Implements:
Blocked-on: null
---
# 441 — Records with no header get one by a command

## What

A repository whose decision records have no header block can give them one with a command: `urzua` writes a
frontmatter header into each record from what the record already says, a person reviews the diff, and the rules that
read a header then apply. Until it has run, every refusal such a repository meets names that command.

## Why

Records with no header are the most common style of the records a newcomer already has, and `urzua init` adopts them
as `header_shape: none` (`MILE-265`). There they stop. Tested with urzua 0.5.1 on two such records on 2026-12-24:

| Command | Result |
|---|---|
| `urzua check` | asks for the files to be renamed; reads no status, date or reference |
| `urzua new adr "Third"` | refused: "cannot generate an identity for a type with no header"; `next_action` is null |
| `urzua migrate ids` | writes nothing; says to "give the type a header block" and not how |

`docs/reference/adopt.md` says to write the frontmatter by hand. So the first thing a newcomer with existing records
does with the tool is edit every one of them without it. A setup run with 0.5.1 met this on 2026-12-24.

`MILE-23` (`WontDo`) was another thing: converting the older header shapes, which no longer exist. `ADR-33` called a
general conversion premature for repositories whose header could still be read; a record with no header cannot be.
`MILE-255`, reading fields from a section without changing the record, is the alternative for a repository that does
not want frontmatter.

## Done means

- A command previews, and with `--apply` writes, a frontmatter header into each record of a type that has none, changing nothing below it; shown by a test over the common style (`# 1. Title`, `Date:`, `## Status`) that compares the body byte for byte.
- It takes a field's value only from what the record states in a declared or recognised place, reports each record and field it could not fill, and writes no guess; shown by a test with a record that states no status and one whose status is prose.
- A second run changes nothing, and a record it cannot convert is reported and left as it was; shown by a test.
- The type's configuration is proposed with it (the header shape, the fields found, the status values seen), so that `urzua check` runs on the converted records and `urzua new` creates the next one; shown by a test from `urzua init` to `urzua new`.
- `urzua new` and `urzua migrate ids` on a type with no header name the command as `next_action`; shown by a test.
- `docs/reference/adopt.md` gives the command in place of the hand edit.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Initial record, `Status: Planned`. **Why:** a setup run on 0.5.1 could use neither `urzua new` nor `urzua migrate ids` on records with no header; reproduced the same day. Priority and phase are the filing agent's, for the maintainer to change. | **structural** |
