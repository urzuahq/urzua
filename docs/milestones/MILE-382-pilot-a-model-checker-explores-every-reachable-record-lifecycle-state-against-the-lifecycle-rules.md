---
Stable-Id: 01M8R8ZJQCSVZ2T2NNJXYY9QM4
Status: Planned
Phase: '1'
Track: schema-governance
Blocked-on: —
---
# 382 — Pilot: a model checker explores every reachable record lifecycle state against the lifecycle rules

## What

A bounded model of the record lifecycle, checked exhaustively: a few records of each declared type, their statuses, the moves between them, `Blocked-on` between records, delivery evidence, and who made each move. A model checker visits every reachable state within the bounds, and in each one the engine's own lifecycle judgements (`StatusModel::allows`, `is_terminal`, the `authority` gate, the delivery judgement `fix --apply` writes from) must agree with properties written by hand from the type specs. The pilot uses stateright, a Rust library under the MIT licence, in a test-only crate that calls urzua-core directly and ships in no release artifact. everystate, a TLA+ checker under the MIT licence, is the alternative if a spec separate from the code reads better. Its `conform` mode could later check this repository's revision logs as real traces.

## Why

The lifecycle is the part of urzua whose bugs are hardest to see from one record: a status a declared transition table can reach but no spec allows, a `fix --apply` repair that writes a move the table refuses, a gated move that only an unusual sequence of edits reaches. Today each rule has example tests, and each example covers the sequences someone thought of. AGENTS.md's "Verify before trusting" asks for a test that fails on broken code. A model checker produces such a test for every reachable state within its bounds, not only for the sequences someone wrote down.

## Done means

- A test-only crate under `rust/crates/` models records of each type this repository's `.urzua/config.yaml` declares, with moves by an agent, the maintainer and `fix --apply`, `Blocked-on` set and cleared, and delivery items resolved and unresolved. The bounds (records per type, items per record, depth) are stated in the crate and in its report.
- Each property is written from a spec or ADR it cites, not derived from the engine code it checks. They include: a move the type's transitions do not list is reported by `status.transition-allowed` and a listed move is not; every declared status is reachable from an initial status, matching `status.unreachable-state`; an agent's move to a status the `authority` gate names is refused (`ADR-89`); `fix --apply` writes only a move the transitions allow, never downgrades a success status, and a second run changes nothing (`ADR-96`); a record whose `Blocked-on` names a record at a terminal status is reported by `narrative-field.stale`; and each success status is reached at least once, so a model that reaches nothing cannot pass.
- Each property is shown failing on a deliberately broken variant before it counts (a mutated transition table, a flipped gate, a repair that downgrades), and the broken variant and its counterexample trace are kept as a test.
- The milestone records the commit the model last matched. The model's evidence is pinned to the lifecycle code it drives, so a change to that code makes the pin stale and asks for a re-run before a re-pin.
- The report states that a pass covers only the model and its bounds, with the number of states visited, and the run fits in CI's time budget or runs as a separate job.
- `cargo deny` and `cargo machete` pass with the new dependency.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** decision 449, by the maintainer on 2026-12-01: "yes, plan it" (a pilot that model-checks the record lifecycle). | **structural** |
