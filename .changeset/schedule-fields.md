---
default: minor
closes: []
---

# A record type can declare a target date, an estimate and a priority

A record type declares `schedule: {target, estimate, priority, priority_order}`, each naming a field
the type already declares. `urzua roadmap` then orders the records of each wave and of the ready set
by priority, then target date, then id, and reports `target`, `estimate` and `priority` on each
record. The new rule `schedule.past-target` (on at `info` wherever a type declares `target`)
reports a record whose target date has passed while its status is not a finishing one; its level is
set under `rules:` like any rule's.
