---
Stable-Id: 01M9DFG5F8ZHPMV6NHPSSPPWHR
Status: Planned
Phase: '1'
Track: roadmap
Implements: ADR-82
Blocked-on: —
---
# 410 — A roadmap across repositories with declared target, estimate and priority fields

## What

`urzua roadmap` orders work by fields a repository declares, not only by its dependency graph: a
target date, an estimate and a priority are configuration any type may declare. A rule reports a
target that has passed on a record that is not done, at the level the configuration sets. The roadmap
renders as an HTML page and merges several repositories' roadmaps into one.

## Why

On 2026-12-09 the maintainer asked every domain for its milestones, next work and timeline, and the
answer was assembled by hand into an org roadmap page. In the maintainer's words (relayed by central,
2026-12-09): "we are really lacking on as an organization is actual prioritization and timelineing
out of work", and the roadmap "should come from urzua, not a hand-made page". `urzua roadmap`
(`ADR-82`) already computes waves, the ready set and the critical path, but on this repository's own
corpus the ready set holds 195 records with nothing to order them, and no record carries a date it
is due. `RFC-50` lets a record cite one in a sibling repository; nothing merges their roadmaps.

## Done means

- A type can declare a target-date, estimate and priority field in configuration, by any field name;
  the engine names none of them. `urzua explain --types` lists the declaration.
- A rule reports a record whose declared target date is before `--as-of` (default today) while its
  status is not one of its type's done statuses. Its level is configurable, `info` by default, and
  it examines and counts only records of types that declare a target field.
- `urzua roadmap` orders the records within each wave and within the ready set by the declared
  priority field, then by target date, then by identifier, and reports each record's target, estimate
  and priority in its JSON.
- This repository's own configuration declares the three fields on `milestone`, and
  `urzua roadmap` on its own corpus reports them for at least one milestone.
- `urzua roadmap --format html` writes one page (waves, the ready set by group, targets with the
  past-due ones marked), and `--serve` serves it as `urzua board --serve` does.
- `urzua roadmap --repo <path>` (repeatable) merges each repository's roadmap, each read under its own
  configuration, and resolves a dependency that cites a record in a sibling repository (`RFC-50`).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Planned`. **Why:** central's go on 2026-12-09 ("Yes: file the MILE and do 1+4 first. Keep it general: Target, Estimate and Priority are config any repo can declare ... and the overdue rule's level is configurable"), after the maintainer asked for the org roadmap to come from urzua. | **structural** |
> | 2026-12-09 | First part, this pull request: a type declares `schedule` (`target`, `estimate`, `priority`, `priority_order`); the rule `schedule.past-target` (default `info`, examines only types that declare `target`); `urzua roadmap` orders each wave and the ready set by priority, then target, then id, and reports `target`, `estimate` and `priority`. Remains: this repository declaring the fields on `milestone`, the HTML page and `--serve`, and `--repo`. Status stays `Planned`; no `Realized-by` until it is delivered. | **structural** |
> | 2026-12-09 | Second part, this pull request: `urzua roadmap --format html` writes one page (waves, the ready set by group, the critical path, blocked records, each declared target with a past-due one marked by `schedule.past-target`'s own test) and `--serve` serves it through `urzua board`'s server. Remains: this repository declaring the fields on `milestone`, and `--repo`. Status stays `Planned`; no `Realized-by` until it is delivered. | **structural** |

