---
Stable-Id: 01M8R8GYM3PPFV3AD6ZMX8ZK3Q
Status: Planned
Phase: '1'
Track: engine-extensibility
Blocked-on: —
Depends-on: MILE-254
---
# 380 — A record's identity can come from the folder that holds it

## What

Let a record type say that a record is a folder holding one file of a fixed name, and that the record's identity is the folder's name, with no number in it. Other files in the folder belong to the record.

## Why

`identity` reads only a file name, and its pattern must capture a `prefix` and a `number` (`docs/reference/config.md`, Record types). `MILE-254` lets records sit in nested folders, but a nested record still needs a numbered file name. A layout where each record is a folder with a fixed file name, named by a slug, cannot be read at all: every file has the same name and none carries a number. This repository has such files of its own: the agent commands under `.claude/commands/` and `plugins/claude-code/commands/` are frontmatter Markdown named by a slug, with two copies that nothing compares. The public Agent Skills format is the same shape: a folder named after the skill, holding `SKILL.md`, whose `name` field must equal the folder name.

A slug identity with no number is a change to what an id is, which `urzua new`, pointers and the graph all read, so the shape of it may need an RFC before this is built.

## Done means

- A type declaring folder identity discovers each folder under its `dir` that holds the declared file name, and `urzua explain` reports the record with the folder name as its id. A fixture with nested folders shows it.
- A folder under the type's `dir` that lacks the declared file is a finding naming the folder, and two folders with the same name in one type are a duplicate finding.
- A declared field that must equal the folder name (`filename.title-consistency` generalised to identity) is a finding when it differs.
- A pointer or narrative field can name a folder-identity record and resolves it, shown in `urzua graph`.
- A configuration that does not declare folder identity behaves as before, shown by the existing identity tests passing unchanged.
- The configuration reference and `SPEC-3` document the declaration.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** filed from a review of what a record type cannot yet declare, ordered by the maintainer on 2026-12-01 ("Happy with order, let's mile it out"). | **structural** |
> | 2026-12-07 | `Phase` 2 -> 1. **Why:** skill linting (`RFC-52`) needs a record's identity to come from its folder, and the maintainer moved skill linting to the front of Phase 1, relayed by central on 2026-12-07: "But shouldn't skill linting ship in phase one? ... So we just move it to the front of phase one". This supersedes decision 1132's page answer (b). | **structural** |
