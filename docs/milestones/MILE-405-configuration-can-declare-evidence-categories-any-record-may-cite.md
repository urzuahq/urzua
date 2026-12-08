---
Stable-Id: 01M98XGP2YCPET63WJ1AQEJQMV
Status: Planned
Phase: '1'
Track: engine-extensibility
Blocked-on: —
Implements: RFC-52, ADR-111
---
# 405 — Configuration can declare evidence categories any record may cite

## What

Build `RFC-52`'s option 4: a configuration declares an evidence category beyond the built-in `spec`, `code`, `test` and `record` under `embodiment.tiers`, and any record type may cite it in `Realized-by`, pinned like any locator. urzua reads the cited file and never runs it.

## Why

Evidence categories are fixed in code (`rules/embodiment.rs`, `parse_realized_by`), and a locator with any other prefix is dropped without a word, so a record whose proof is a result file (an eval run, a benchmark output) cannot carry that proof as evidence. Decision 1206 (org status page, 2026-12-07), the maintainer's answer: "C: make evidence categories declarable under embodiment.tiers now, so any type can declare a result category".

## Done means

- A category declared under `embodiment.tiers` (for example `result`) is accepted in `Realized-by` by every record type, and a pinned locator of that category counts as evidence at the tier the declaration gives it, shown by `urzua check` and `urzua explain` on a fixture.
- Editing a pinned result file is reported as drift, as for any pinned locator, by a test that edits the file after pinning it.
- A `Realized-by` locator whose prefix neither a built-in nor a declared category names is a finding naming the prefix and the record, not dropped silently (`SPEC-1`).
- A configuration that declares no extra category reports exactly as before, shown by this repository's own `urzua check docs/` before and after.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`. **Why:** decision 1206 (org status page, 2026-12-07), the maintainer's answer: "C: make evidence categories declarable under embodiment.tiers now, so any type can declare a result category". | **structural** |
> | 2026-12-08 | `Blocked-on` moved from `RFC-52` to `ADR-111`, the `Proposed` ADR that decides it. `Status` unchanged. **Why:** the maintainer accepted `RFC-52` and `RFC-54` on the org status page (tasks 1494 and 1495, 2026-12-08), and decision 1195 (org status page, 2026-12-07) set the order of an accepted RFC, then its ADR, then the build: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". | **structural** |
> | 2026-12-08 | `Blocked-on` cleared and `Implements` gains `ADR-111`: the ADR it waited on is accepted. `Status` unchanged. **Why:** the maintainer accepted `ADR-111` on the org status page (task 1828, 2026-12-08, commit a0d3d1d). | **structural** |
