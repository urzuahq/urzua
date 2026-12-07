---
Stable-Id: 01M993208N2YWMAC6B8MEYQG4S
Status: Open
Found-in: 'filing MILE-406, 2026-12-07: `urzua check --base` reported header.scaffold-mismatch on it'
Realized-by:
Implements: MILE-103
---
# 260 — The milestone scaffold has no Implements line, so a milestone that sets it as AGENTS.md asks reads as a scaffold mismatch

## What was wrong

`AGENTS.md` ("Use the tool on itself") tells an agent to track planned work with `urzua new milestone` and to "set `Phase`, `Track`, and `Implements` ... honestly". `urzua new milestone` writes `Stable-Id`, `Status`, `Phase`, `Track` and `Blocked-on`, and no `Implements`, because `.urzua/templates/milestone.md` has no `Implements` line. A milestone that follows the instruction therefore differs from the scaffold, and `header.scaffold-mismatch` reports it ("'Implements' is not a field urzua new writes"). MILE-406 and MILE-380 carry the finding. The bug scaffold has the same gap: `AGENTS.md` asks a bug to cross-link the milestone that plans its fix "via a real `Implements` pointer", and `urzua new bug` writes none, so this record carries the finding too.

The rule is `info` here and measures `MILE-103` item 3. Records that follow this repository's own instructions inflate that measure, so it no longer tells hand-authoring apart from correct use.

## Why nothing caught it

The template was checked for producing a valid record (`#445`), not against the fields `AGENTS.md` asks an author to set. Nothing compares the two.

## References

- `MILE-103` (item 3, the scaffold-mismatch measure), `.urzua/templates/milestone.md` (a protected path: the fix is a maintainer edit or a page Apply), `AGENTS.md` "Use the tool on itself".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Open`. **Why:** found while filing MILE-406; the template is a protected path, so the fix goes to the maintainer as a patch. | **structural** |
