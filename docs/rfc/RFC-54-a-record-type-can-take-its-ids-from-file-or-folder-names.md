---
Stable-Id: 01M98D7R1VFEDJ42VZNF9YR2GB
Status: Accepted
Date: 2026-12-07
Accepted-on: 2026-12-08
Author: beauwilliams
Supersedes / Superseded-by:
Deciders: beauwilliams
---
# 54 — A record type can take its ids from file or folder names

## Summary

Let a record type declare `identity: {from: name}`, so a record's id is its file name without extension, or its folder name when the type declares `layout: folder` (`RFC-52`). No number is read and `urzua new` assigns none. Two records with the same name id in one type are a duplicate finding, a field can be required to equal the id, and pointers and `urzua graph` resolve a name id like a numbered one. The option is off unless declared, and any type can use it.

## Motivation

Every record id today is a prefix and a number. `ADR-36` made `TYPE-N-slug.md` the default file name, and a declared `identity` pattern must capture both a `prefix` and a `number` (`docs/reference/config.md`, Record types). `record_id` builds the id as `{prefix}-{number}` and returns nothing for a file name that carries no number (`rules/shared.rs`), so such a file is never an addressable record.

Some structured prose is named, not numbered, and its name is part of how it is used:

- **This repository's agent commands.** `.claude/commands/` and `plugins/claude-code/commands/` hold frontmatter Markdown named by slug (`done.md`, `repin.md`); the file name is the command an agent types. Four exist in both directories, and nothing compares them (`RFC-52`, Motivation).
- **The Agent Skills format.** Each skill is a folder named after the skill, holding `SKILL.md`, whose `name` field must equal the folder name.
- **Any corpus named by slug**, an ADR set included, that wants urzua without renaming every file to carry a number.

`RFC-52` covers the folder layout and field patterns these need. The id is a separate change because `urzua new`, pointers, the graph and every rule that reads `record_id` depend on what an id is.

## Proposal

1. **Declaration.** `identity: {from: name}` on a record type. Under `layout: file` (the default) the id is the file name without extension; under `layout: folder` it is the folder name. The existing `identity: {from: filename, pattern: ...}` and the default `TYPE-N-slug.md` convention are unchanged, and a type declares one form or the other.
2. **Duplicate ids.** Two records with the same name id in one type, across `dir` and `extra_dirs` (which share one id namespace), are a finding naming both paths.
3. **A field equal to the id.** A type can name a header field that must equal the record's id, `filename.title-consistency` generalised from a number to a name; a value that differs is a finding naming the field, the value and the id.
4. **Pointers and the graph.** A pointer or narrative field that names a name-id record resolves it, and `urzua graph` shows the edge. An unresolvable name is a `pointer.resolution` finding, as an unresolvable number is.
5. **`urzua new`.** For a name-id type, `urzua new <type> <name>` writes the file or folder under that name and assigns no number. A name already taken in the type is refused, naming the existing record. `Stable-Id` is still assigned (`ADR-21`).
6. **No silent no-op.** The report counts the records whose id was read from a name, so a declaration that matched nothing is not read as a clean pass (`SPEC-1`).

### Decided

- **A separate RFC, then an ADR, then `MILE-380`.** Decision 1195 (org status page, 2026-12-07), the maintainer's answer: "A: a separate RFC for name-based ids, then an ADR, then MILE-380".
- **Ids from file or folder names are a general option.** The maintainer, relayed by central on 2026-12-07, agreeing that the engine gains `layout: folder` and an id taken from the file or folder name as options any type can use, so that skill and command are pure configuration: "yep agree".
- **Grammar, uniqueness and the pointer form.** A name id holds lowercase letters, digits and hyphens and is not all digits; it is unique within its type; a pointer or citation names it as the type's prefix joined to the name (`CMD-done`), in the form today's reference detection reads (`ADR-36`), and the not-all-digits rule keeps `CMD-done` distinct from `CMD-12`. Today's `is_record_reference` accepts only an all-digit last segment, so building this extends it to accept a name for a type that declares name ids. Decision 1209 (org status page, 2026-12-07), the maintainer's answer: "A: lowercase letters, digits, hyphens, not all digits; unique per type; pointer is prefix plus name (CMD-done), reusing today's reference detection".

- **How `urzua new` forms the name.** `urzua new <type> <title> --name <name>` takes the name verbatim and refuses one outside the grammar; without `--name`, the name is derived from the title (lowercased, other characters turned to hyphens), and a result that is empty or all digits is refused. Decision 1216 (org status page, 2026-12-07), the maintainer's answer: "C: both: verbatim when given with --name, else derived from the title".
- **Two safeguards on a derived name.** (1) When `urzua new` derives the name from the title, its JSON report states the id it chose and that it was derived (not given), so the caller sees it before committing. (2) A name, derived or given, that already exists in the type is refused with a finding and a `next_action` that suggests `--name`; `urzua new` never adds a suffix to make a name unique (no `pdf-tools-2`). Agents always pass `--name`; deriving from the title is a convenience for people, and the shipped profile documentation says so. Added at the maintainer, relayed by central on 2026-12-07: "happy with added 2 safeguards".

## Open questions

None. Every question this RFC raised has a recorded answer above.

## Non-goals

- Renaming any numbered record, or changing the default numbered convention.
- Replacing `Stable-Id`, the ULID every record carries apart from its display id (`ADR-3`, `ADR-21`).
- The folder layout and attachments, which are `RFC-52`'s.

## References

- `ADR-36` (filename ids), `ADR-21` (`Stable-Id`), `SPEC-1` (no silent no-op), `SPEC-3` (configuration).
- `RFC-52` (folder records and field patterns), `MILE-380` (folder records and name ids, the build), `MILE-254` (nested record directories).
- The Agent Skills format: agentskills.io.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Draft`. **Why:** decision 1195 (org status page, 2026-12-07), the maintainer's answer: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". | **structural** |
> | 2026-12-07 | Grammar, uniqueness and the pointer form moved from Open questions to Decided; one question left, how `urzua new` forms the name. `Status` unchanged. **Why:** decision 1209 (org status page, 2026-12-07), the maintainer's answer: "A: lowercase letters, digits, hyphens, not all digits; unique per type; pointer is prefix plus name (CMD-done), reusing today's reference detection". | **substantive** |
> | 2026-12-07 | The last open question, how `urzua new` forms the name, moved to Decided. `Status` unchanged. **Why:** decision 1216 (org status page, 2026-12-07), the maintainer's answer: "C: both: verbatim when given with --name, else derived from the title". | **substantive** |
> | 2026-12-07 | Decided gains two safeguards on a derived name (the chosen id reported as derived; a taken name refused with a `--name` next action, never auto-suffixed) and the guidance that agents always pass `--name`. `Status` unchanged. **Why:** the maintainer, relayed by central on 2026-12-07: "happy with added 2 safeguards". | **substantive** |
> | 2026-12-08 | The pointer-form decision's description corrected: today's `is_record_reference` accepts only an all-digit last segment, so a name pointer reuses the reference form but needs that function extended; decision 1209's quoted answer unchanged. `Status` unchanged. **Why:** an independent review of #722 found the description claimed the existing function finds `CMD-done`, which it does not (`rules/shared.rs`, `is_digit_segment`). | **substantive** |
