---
Stable-Id: 01MA04DPP8WPE1J1NXWZBT3WGA
Status: Open
Found-in: the review of pull request 882, 2026-12-16
Realized-by:
Implements:
---
# 297 — urzua new lists a field as optional when a status rule requires it at the starting status only conditionally

## What was wrong

`urzua new milestone` in this repository reports `Priority` in `to_fill` with `required: false`, though
the record it writes starts at `Planned` and `schedule.require_priority: ["Planned", "InProgress"]` in
`.urzua/config.yaml` requires a `Priority` at that status. Observed on main (1a3a409) with urzua 0.4.28:
the scaffold's `to_fill` entry is `{"field": "Priority", "required": false, ...}`, and the record fails
`schedule.priority-missing` until a person fills it.

`required` in `to_fill` is computed in `rust/crates/urzua-core/src/new_record.rs` (the `required` closure
in the scaffold) only from the type's `required_fields`. A requirement that holds at the status the record
starts at, from `schedule.require_priority` or from a `statuses.require` rule whose `when` includes that
status, is not read. An agent or a person following `to_fill` leaves the field empty and the record fails
`check`.

## Why nothing caught it

The drafting tests fill every field the template names, whether `to_fill` marks it required or not, so no
test asserts that `to_fill.required` agrees with the rules that will judge the record. BUG-294 (the
template had no `Priority` line at all) was the visible symptom; the template now asks for it, but the
report still calls it optional.

## References

- `rust/crates/urzua-core/src/new_record.rs`, the `required` closure next to the `to_fill` push.
- BUG-294, the template half; SPEC-12, which documents `to_fill`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-16 | Initial record, filed `Open`. **Why:** raised by the review of pull request 882 as the root of BUG-294; filed at the orchestrator's request. | **structural** |
