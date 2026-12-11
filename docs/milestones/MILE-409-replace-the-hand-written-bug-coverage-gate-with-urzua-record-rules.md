---
Stable-Id: 01M9DCQ0JGGRGE607SMRRWW54T
Status: Planned
Phase: '1'
Track: engine-extensibility
Implements: ADR-113
---
# 409 — Replace the hand-written bug coverage gate with urzua record rules

## What

Replace the hand-written bug coverage gate (`acceptance_bug_gate.rs`) with urzua's own rules, as `ADR-113` decides: Fixed bugs cite their acceptance case as pinned `acceptance:` evidence, exceptions are waivers, and a new bug waiver needs the maintainer's approval.

## Why

Decision 1930 (2026-12-09), the maintainer relayed by central: "we should be dog fooding as much as possible. So, I approve all this". The gate is a second checker beside the engine, built with no decision record (`ADR-113`, Context).

## Done means

- `.urzua/config.yaml` declares an `acceptance` evidence category under `embodiment.tiers`, and the bug type's `delivered_tiers` name only its tier, so `urzua check docs/` reports a Fixed bug that cites no acceptance case and has no waiver as a `status.delivery-agreement` finding; shown by a planted bug in a fixture.
- Every Fixed bug that an acceptance case tagged on 2026-12-09 cites that case in `Realized-by`, pinned with `urzua fix --pin`.
- Each `bug-ledger.yaml` entry is a permanent waiver of `status.delivery-agreement` with a `Category` and the ledger's reason; each gap-list entry is a waiver with an `Expires`; the 7 code-only Fixed bugs named in `ADR-113` get a case or a waiver.
- A pull request that adds a waiver of `status.delivery-agreement` on a bug fails `diff.decider-required` until the maintainer approves at its head, shown by a test that adds one; where the engine does not yet treat a new record as a gated move, that capability is built first, with its own test.
- `acceptance_bug_gate.rs`, `acceptance/bug_gate.rs`, `bug-ledger.yaml`, `bug-gaps-*.yaml`, `bug-gap-ceilings.tsv` and the `bug-lists-grow` label's use in the workflow are removed, and `SPEC-4`'s "Bug coverage gate" describes the rules; `urzua check docs/` is not blocking on the result.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Planned`. **Why:** decision 1930 (2026-12-09), the maintainer relayed by central: "So, I approve all this"; `ADR-113` records the decision. | **structural** |
> | 2026-12-10 | `Blocked-on: ADR-113` removed: the maintainer accepted `ADR-113` in a71af2c, so nothing blocks the work. | **structural** |
