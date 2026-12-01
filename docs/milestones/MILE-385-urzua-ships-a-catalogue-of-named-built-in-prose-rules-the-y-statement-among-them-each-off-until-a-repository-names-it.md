---
Stable-Id: 01M8RC7E64H4XDHSZFJH5VH2VH
Status: Planned
Phase: '1'
Track: section-checks
Blocked-on: RFC-53 -- whether a built-in may name a format is decided there
---
# 385 — urzua ships a catalogue of named built-in prose rules, the Y-statement among them, each off until a repository names it

## What

urzua ships a catalogue of named built-in prose rules that a repository turns on by name and configures, and that its own declared rules (`MILE-384`) extend. The Y-statement shape (MADR's short-form decision sentence) and `table-min-rows` become catalogue entries instead of special cases of `sections`.

## Why

The engine already ships prose checks, each wired through its own key: the `y-statement` and `table-min-rows` shapes under `sections.required`, the closing verbs of `claim.status-agreement`, and the placeholder words of `field.quality` (`MILE-233` moved their vocabularies into configuration one at a time). A repository cannot list them in one place, and a new one means another key. A catalogue gives one place to list, turn on and configure them, with the same matcher custom rules use (`RFC-53`).

## Done means

- `urzua rules` lists each built-in prose rule with its options. A built-in runs only when a repository names it, and a configuration that names none behaves as before.
- The Y-statement check is a catalogue entry with its configurable `phrases`, and a configuration using today's `shape: y-statement` key reports exactly the same findings, shown by the existing section-shape tests passing unchanged.
- `table-min-rows` is a catalogue entry on the same terms.
- A repository's own prose rule and a built-in run side by side, and a test shows both reporting on one record.
- `SPEC-2`, `SPEC-3` and the configuration reference document the catalogue, and the decision `RFC-53` leaves open on naming a format is applied as decided.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record. **Why:** the maintainer on 2026-12-01, relayed through the org orchestrator, set prose rules as a direction: urzua ships built-in prose rules, MADR-lite among them, and a repository adds its own regexes in configuration, extending the built-ins. | **structural** |
