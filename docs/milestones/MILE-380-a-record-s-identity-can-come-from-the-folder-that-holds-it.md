---
Stable-Id: 01M8R8GYM3PPFV3AD6ZMX8ZK3Q
Status: Planned
Phase: '1'
Track: engine-extensibility
Blocked-on: —
Depends-on: MILE-254
Implements: RFC-52, RFC-54, ADR-111, ADR-112
---
# 380 — A record's identity can come from the folder that holds it

## What

Build `RFC-52`'s folder layout and `RFC-54`'s name-derived ids as declarations any record type can use. `layout: folder` with `entry: <file name>` makes each record a folder: the entry file holds the header and body, and every other file in the folder is an attachment of the record. `identity: {from: name}` takes a record's id from its folder name, or from its file name without extension under the default `layout: file`, with no number in it. The two are independent: a folder record can keep a numbered id, and a single-file record can take a name id.

## Why

`identity` reads only a file name, and its pattern must capture a `prefix` and a `number` (`docs/reference/config.md`, Record types). `MILE-254` lets records sit in nested folders, but a nested record still needs a numbered file name, and every record is one file, so files that belong to a record cannot be declared. Any corpus of structured prose named by slug, or kept as a folder with attachments, cannot be read: an ADR kept beside its diagrams, the agent commands under `.claude/commands/` and `plugins/claude-code/commands/` (frontmatter Markdown named by a slug, with copies that nothing compares), and the public Agent Skills format (a folder named after the skill, holding `SKILL.md`, whose `name` must equal the folder name). The engine stays general: skills and commands are `urzua init` profiles over these options, with no code that names either (`RFC-52`, decision 1172).

A name id with no number changes what an id is, which `urzua new`, pointers and the graph all read. Decision 1195 (org status page, 2026-12-07) put it in its own RFC first: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". The name-id items below are built to the grammar the ADR deciding `RFC-54` fixes; the folder-layout and attachment items are not blocked on it.

## Done means

- A type declaring folder identity discovers each folder under its `dir` that holds the declared file name, and `urzua explain` reports the record with the folder name as its id. A fixture with nested folders shows it.
- A folder under the type's `dir` that lacks the declared file is a finding naming the folder, and two folders with the same name in one type are a duplicate finding.
- A declared field that must equal the folder name (`filename.title-consistency` generalised to identity) is a finding when it differs.
- A pointer or narrative field can name a folder-identity record and resolves it, shown in `urzua graph`.
- A configuration that does not declare folder identity behaves as before, shown by the existing identity tests passing unchanged.
- The configuration reference and `SPEC-3` document the declaration.
- `layout: folder` with `entry: <file name>`: each folder under the type's `dir` that holds the entry file is one record, read from the entry file, and a fixture shows it. Omitted, `layout` is `file` and discovery is unchanged.
- A body reference to a file in a folder record's folder resolves relative to the folder; a reference to a missing attachment is a finding naming it, an attachment nothing references is a finding naming it, and the report counts the attachments examined.
- `identity: {from: name}` takes the id from the folder name under `layout: folder` and from the file name without extension under `layout: file`; no number is read, `urzua new` assigns none, and `urzua explain` reports the name as the id. A fixture shows each layout.
- Two records with the same name id in one type, across `dir` and `extra_dirs`, are a duplicate-id finding naming both paths.
- A type can declare a field that must equal the record's id, for a file or a folder record; a value that differs is a finding naming the field, the value and the id.
- A pointer or narrative field that names a name-id record resolves it, for a file and a folder record, and `urzua graph` shows the edge.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** filed from a review of what a record type cannot yet declare, ordered by the maintainer on 2026-12-01 ("Happy with order, let's mile it out"). | **structural** |
> | 2026-12-07 | `Phase` 2 -> 1. **Why:** skill linting (`RFC-52`) needs a record's identity to come from its folder, and the maintainer moved skill linting to the front of Phase 1, relayed by central on 2026-12-07: "But shouldn't skill linting ship in phase one? ... So we just move it to the front of phase one". This supersedes decision 1132's page answer (b). | **structural** |
> | 2026-12-07 | Fitted to `RFC-52`'s options 1 and 2: What and Why restated for any record type, `Implements: RFC-52` added, six items added for `layout: folder` and its entry file, attachment findings, name ids for a file or a folder, the duplicate-id finding, a field that must equal the id, and pointer and graph resolution. The six existing items are kept unchanged and unwaived: each is still met by declaring `layout: folder` with `identity: {from: name}`. `Status` unchanged. **Why:** the maintainer, relayed by central on 2026-12-07, agreed that the engine gains `layout: folder` and an id taken from the file or folder name as general options: "yep agree"; and earlier the same day: "we're trying to make this a general engine, not specific to skills or anything. It's just specific to linting records. A skill is just a type of record that can be configured". | **substantive** |
> | 2026-12-07 | `Implements` gains `RFC-54`, `Blocked-on` names it for the name-id items, and Why records decision 1195. No item is waived: the scope is unchanged and only the order of the name-id items moves behind `RFC-54` and its ADR. `Status` unchanged. **Why:** decision 1195 (org status page, 2026-12-07), the maintainer's answer: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". | **structural** |
> | 2026-12-08 | `Blocked-on` moved from `RFC-54` to `ADR-112`, the `Proposed` ADR that decides it; the same name-id items wait, and the folder-layout and attachment items still do not. `Status` unchanged. **Why:** the maintainer accepted `RFC-52` and `RFC-54` on the org status page (tasks 1494 and 1495, 2026-12-08), and decision 1195 (org status page, 2026-12-07) puts an ADR between the RFC and this build: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". | **structural** |
> | 2026-12-08 | `Blocked-on` cleared and `Implements` gains `ADR-111` and `ADR-112`: both ADRs that decide `RFC-52` and `RFC-54` are accepted. `Status` unchanged. **Why:** the maintainer accepted `ADR-111` and `ADR-112` on the org status page (tasks 1828 and 1829, 2026-12-08, commits a0d3d1d and 92dff3b). | **structural** |
