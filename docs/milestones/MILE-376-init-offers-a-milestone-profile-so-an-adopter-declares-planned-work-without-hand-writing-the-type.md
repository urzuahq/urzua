---
Stable-Id: 01M8JAZCZ50HF31WQ06FEXP7SM
Status: Planned
Phase: '1'
Track: integrations
Blocked-on: —
---
# 376 — init offers a milestone profile, so an adopter declares planned work without hand-writing the type

## What

`urzua init --types` offers a built-in `milestone` profile beside `adr`, `rfc`, `spec` and `prd`. It writes the type out as visible configuration (statuses, required fields, sections, `pointer_fields` and `narrative_fields`) with a starter template, so a repository with no records can track planned work without writing the type by hand.

## Why

Planning the org site repository's adoption on 2026-11-29 showed the gap. That repository needs an ADR and a milestone as its first two records, but `init --types` accepts only `adr`, `rfc`, `spec` and `prd` (`rust/crates/urzua-cli/src/commands/init_greenfield.rs`, `profile`). The milestone type therefore has to be copied by hand from this repository's `.urzua/config.yaml`, and a type declaring either `pointer_fields` or `narrative_fields` that omits the other is a `config.pointer-declaration-missing` finding. An adopter who wants to replace a hand-written backlog with records meets the hardest setup step first. Filing this was approved through the org orchestrator the same day ("Yes to filing both milestones as Planned").

## Done means

- `urzua init --types adr,milestone --dir docs` in an empty repository writes a configuration that declares a `milestone` type and a starter template, and `urzua check docs/` then passes on a milestone made with `urzua new milestone`. An integration test in `rust/crates/urzua-cli/tests/` runs those commands.
- `urzua init --help` and `docs/reference/adopt.md` list `milestone` among the profiles.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-29 | Filed as Planned. | **structural** |
