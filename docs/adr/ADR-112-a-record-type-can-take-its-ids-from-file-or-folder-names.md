---
Stable-Id: 01M9B3SA43CEPZ48DDNT7Q1DD3
Status: Accepted
Date: 2026-12-08
Accepted-on: 2026-12-08
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
Derives-from: RFC-54
---
# 112 — A record type can take its ids from file or folder names

## Context

`RFC-54`, accepted by the maintainer on 2026-12-08 (task 1495 on the org status page), proposes
that a record's id can come from its file or folder name instead of a number.

Every record id today is a prefix and a number. `ADR-36` made `TYPE-N-slug.md` the default file
name, a declared `identity` pattern must capture both a `prefix` and a `number`
(`docs/reference/config.md`, Record types), and `record_id` builds `{prefix}-{number}` and returns
nothing for a file name with no number (`rules/shared.rs`), so such a file is never an addressable
record. `is_record_reference` accepts only an all-digit last segment.

Some structured prose is named, and its name is how it is used: this repository's agent commands
(`.claude/commands/` and `plugins/claude-code/commands/`, where the file name is the command an
agent types), the Agent Skills format (a folder named after the skill, whose `SKILL.md` `name` must
equal the folder name), and any corpus named by slug that wants urzua without renumbering. Decision
1195 (org status page, 2026-12-07) split this from `RFC-52` because `urzua new`, pointers, the graph
and every rule that reads `record_id` depend on what an id is: "A: a separate RFC for name-based ids,
then an ADR, then MILE-380".

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A: `identity: {from: name}`, an opt-in declaration any type can use, with a fixed grammar and the existing pointer form | One mechanism for files and folders; numbered types unchanged; pointers keep the `PREFIX-...` form reference detection reads | `is_record_reference` and `urzua new` must learn a second id form |
| B: keep numbers only and require renaming | No engine change | A host format such as Agent Skills fixes the name, so its corpora can never be read |

## Decision

In the context of record corpora named by slug, facing an engine that can address only numbered
records, we decided option A, accepting `RFC-54` as proposed:

1. **Declaration.** A record type may declare `identity: {from: name}`. Under `layout: file` (the
   default) the id is the file name without extension; under `layout: folder` (`ADR-111`) it is the
   folder name. The existing `identity: {from: filename, pattern: ...}` and the default
   `TYPE-N-slug.md` convention are unchanged, and a type declares one form or the other.
2. **Grammar, uniqueness and pointer form.** A name id holds lowercase letters, digits and hyphens
   and is not all digits; it is unique within its type; a pointer or citation names it as the type's
   prefix joined to the name (`CMD-done`), in the form today's reference detection reads (`ADR-36`).
   The not-all-digits rule keeps `CMD-done` distinct from `CMD-12`; building this extends
   `is_record_reference` to accept a name for a type that declares name ids. Decision 1209 (org
   status page, 2026-12-07): "A: lowercase letters, digits, hyphens, not all digits; unique per
   type; pointer is prefix plus name (CMD-done), reusing today's reference detection".
3. **Duplicate ids.** Two records with the same name id in one type, across `dir` and `extra_dirs`
   (one id namespace), are a finding naming both paths.
4. **A field equal to the id.** A type can name a header field that must equal the record's id
   (`filename.title-consistency` generalised from a number to a name); a differing value is a
   finding naming the field, the value and the id.
5. **Pointers and the graph.** A pointer or narrative field naming a name-id record resolves it and
   `urzua graph` shows the edge; an unresolvable name is a `pointer.resolution` finding.
6. **`urzua new`.** For a name-id type, `urzua new <type> <title> --name <name>` takes the name
   verbatim and refuses one outside the grammar; without `--name` the name is derived from the
   title (lowercased, other characters turned to hyphens) and a result that is empty or all digits
   is refused. It writes the file or folder under that name, assigns no number, and still assigns a
   `Stable-Id` (`ADR-21`). Decision 1216 (org status page, 2026-12-07): "C: both: verbatim when given
   with --name, else derived from the title". Two safeguards, the maintainer relayed by central on
   2026-12-07 ("happy with added 2 safeguards"): a derived name is stated in the JSON report as
   derived, not given; and a name, derived or given, that already exists in the type is refused
   with a finding and a `next_action` suggesting `--name`, never auto-suffixed. Agents always pass
   `--name`, and the shipped profile documentation says so.
7. **No silent no-op.** The report counts the records whose id was read from a name, so a
   declaration that matched nothing is not read as a clean pass (`SPEC-1`).

Out of scope, as `RFC-54` states: renaming any numbered record or changing the default numbered
convention, replacing `Stable-Id` (`ADR-3`, `ADR-21`), and the folder layout and attachments
(`ADR-111`).

## Reversibility

Moderate to hard once used. The declaration is opt-in, so withdrawing it affects only types that
declared it, but every pointer written in the `PREFIX-name` form across such a corpus would stop
resolving, and records would need numbers assigned. `Stable-Id` survives either way, so identity
history is not lost.

## Consequences

- `MILE-380`'s name-id items are built to this grammar; its folder-layout items follow `ADR-111`.
- `record_id`, `is_record_reference`, `urzua new`, pointer resolution and the graph each gain a
  second id form; every rule that reads `record_id` must be checked against a name id.
- A type cannot mix numbered and name ids; a corpus switching form is a rename, not a declaration.
- Agents must pass `--name`; a title-derived name is a convenience for people and can collide,
  which is refused rather than suffixed.

## References

- `RFC-54`, the proposal; `ADR-111` and `RFC-52`, folder records and field formats.
- `ADR-36` (filename ids), `ADR-21` and `ADR-3` (`Stable-Id`), `SPEC-1` (no silent no-op), `SPEC-3`
  (configuration).
- `MILE-380` (the build), `MILE-254` (nested record directories).
- The Agent Skills format: agentskills.io.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Filed `Proposed`. **Why:** `RFC-54` was accepted by the maintainer on the org status page (task 1495, 2026-12-08), and decision 1195 (org status page, 2026-12-07) set the order: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". Acceptance of this record is the maintainer's. | **structural** |
