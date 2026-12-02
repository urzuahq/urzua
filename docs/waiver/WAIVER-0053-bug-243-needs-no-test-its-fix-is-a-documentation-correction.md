---
Stable-Id: 01M8SQ7JT2D7G19H7HEG3MFG7H
Rule: status.delivery-agreement
Scope: docs/bugs/BUG-243-spec-18-says-only-a-human-moves-a-spec-to-shipped-but-no-authority-gate-names-a-spec-status.md
Reason: "Fixed by rewording `SPEC-18`'s `Status` row to say a spec reaches `Shipped` on its delivery evidence with no decider gate, matching `.urzua/config.yaml`'s `authority.gates`. The fix is to a spec's prose; no mechanical check compares a type spec's statements about who may move a record with the `authority` table, so no test applies to the correction."
Category: docs-or-workflow-only
---
# WAIVER-0053 — BUG-243 needs no test: its fix is a documentation correction

## What this covers

`status.delivery-agreement` reports `BUG-243`: its `Status` is `Fixed`, but no `Realized-by` evidence computes to a delivered tier. Fixed by rewording `SPEC-18`'s `Status` row to say a spec reaches `Shipped` on its delivery evidence with no decider gate, matching `.urzua/config.yaml`'s `authority.gates`. The fix is to a spec's prose; no mechanical check compares a type spec's statements about who may move a record with the `authority` table, so no test applies to the correction.

The waiver has no `Expires`: the cause is a permanent fact about the record, and the `permanent` declaration in `.urzua/config.yaml` allows it under `docs-or-workflow-only`. It is reported by `waiver.matches-nothing` if the record gains evidence and the finding stops.

## References

- `docs/bugs/BUG-243-spec-18-says-only-a-human-moves-a-spec-to-shipped-but-no-authority-gate-names-a-spec-status.md` — the record whose status this waives.
- `SPEC-18` — the corrected `Status` row.
- `ADR-84` — the rule; `ADR-86` — permanent waivers under a declared category.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Filed with the `SPEC-18` correction that fixes `BUG-243`. **Why:** the record is `Fixed` with a reason no test can cover, stated in `Reason`. | **substantive** |
