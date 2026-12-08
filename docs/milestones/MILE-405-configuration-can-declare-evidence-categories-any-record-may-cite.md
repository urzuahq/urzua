---
Stable-Id: 01M98XGP2YCPET63WJ1AQEJQMV
Status: Planned
Phase: '1'
Track: engine-extensibility
Blocked-on: RFC-52 -- waits on its acceptance and the ADR that decides it
Implements: RFC-52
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
