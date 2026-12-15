---
Stable-Id: 01M8R8ZJQCSVZ2T2NNJXYY9QM4
Status: Planned
Phase: '2'
Track: schema-governance
Blocked-on: —
Priority: P3
---
# 382 — Pilot: a model checker explores every reachable record lifecycle state against the lifecycle rules

## What

A TLA+ specification of the record lifecycle, checked exhaustively with everystate, pinned at 0.4.5 (tag `v0.4.5`, commit `c35d81d83308`, MIT). The spec covers a few records of each declared type: their statuses, the moves between them, `Blocked-on` between records, delivery evidence, and who made each move. everystate visits every reachable state within the bounds and checks the lifecycle properties as invariants. Its `conform` mode then checks that urzua behaves like the spec. A Rust test drives urzua-core through sequences of moves and writes each run as a trace, and each trace must be a behaviour of the spec. This repository's own revision logs are checked the same way, read as status-move traces. everystate runs as a pinned tool, not a Cargo dependency.

## Why

The lifecycle is the part of urzua whose bugs are hardest to see from one record: a status the declared transition table can reach but no spec allows, a `fix --apply` repair that writes a move the table refuses, a gated move that only an unusual sequence of edits reaches. Today each rule has example tests, and each example covers the sequences someone thought of. AGENTS.md's "Verify before trusting" asks for a test that fails on broken code. A model checker produces such a test for every reachable state within its bounds, and a spec written apart from the code cannot inherit the code's mistakes.

## Done means

- A TLA+ spec and its `.cfg` under `rust/crates/urzua-cli/tests/lifecycle/` (class `engine` in `.garita/config.yaml`, which `rust/**` matches) model records of each type this repository's `.urzua/config.yaml` declares `statuses` for (six of its seven types; the waiver type declares none), with moves by an agent, the maintainer and `fix --apply`, `Blocked-on` set and cleared, and delivery items resolved and unresolved. The spec's status values, initial statuses and transition tables are written from the types' `statuses` in `.urzua/config.yaml`, the bounds (records per type, items per record) are stated in the `.cfg`, and a test fails when the spec and the config disagree on any of them.
- Each invariant is written from a spec or ADR it cites, not from the engine code. In the spec an actor may attempt any move, and the move is applied only through a modelled check written from the type specs; the invariants read the declared tables directly, and a broken variant mutates the modelled check, never the table both sides read, so no invariant holds by construction. They include: every move applied is one the type's transitions list; every declared status is reachable from an initial status; an agent never moves a record to a status the `authority` gate names (`ADR-89`); `fix --apply` writes only a move the transitions allow, never downgrades a success status (`ADR-96`), and a second run changes nothing (this milestone's own requirement); and a record whose `Blocked-on` names a record at a terminal status is one `narrative-field.stale` reports. A reachability check shows each success status is reached, so a spec that reaches nothing cannot pass.
- Each invariant is shown failing on a deliberately broken variant before it counts (a mutated transition table, a flipped gate, a repair that downgrades). The variant and everystate's counterexample trace are kept and run as a test.
- A Rust test drives the engine's own judgements (`StatusModel::allows`, the agent gate in `urzua harness` through `rust/crates/urzua-cli/src/harness/gate.rs` with the gates `authority.rs` supplies, the delivery judgement and `fix --apply`) through generated move sequences and writes each run as a JSONL trace, and `everystate conform` accepts every trace. A trace from code broken on purpose is rejected, naming the first step the spec does not allow.
- `everystate conform` runs in CI over this repository's real traces. From revision logs: the rows that state a status move (the tool-authored "recomputed `Status`" rows, which name the stated and computed values, and rows naming a move from one status to another), each record's rows in date order forming one trace. From reports: each status repair `urzua fix` reports (the stated value and the value it writes). A move dated before its type declared `transitions` is reported apart and does not fail the run; a later move that does not conform fails the test, naming its record and row, unless it is listed with a reason in an exceptions file beside the spec.
- A revision row of this milestone records the commit the spec and traces last matched. Its evidence pins the code the spec tracks: `rust/crates/urzua-core/src/status_model.rs`, `rust/crates/urzua-core/src/authority.rs`, `rust/crates/urzua-core/src/fix.rs`, `rust/crates/urzua-core/src/rules/status.rs` and `rust/crates/urzua-core/src/rules/delivery_items.rs` and `rust/crates/urzua-cli/src/harness/gate.rs`. A change to any of them makes the pin stale and asks for a re-run before a re-pin.
- The report states that a pass covers only the spec and its bounds, and gives everystate's version and the number of distinct states. It runs in CI with everystate installed at the pinned version, a workflow change the maintainer makes.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer on 2026-12-01, through the status page: "yes, plan it" (a pilot that model-checks the record lifecycle). | **structural** |
> | 2026-12-01 | Tool set to everystate, pinned at 0.4.5 (`c35d81d83308`), per the maintainer on 2026-12-01, relayed through the org orchestrator: "use everystate only ... Don't plan around stateright." | **structural** |
> | 2026-12-01 | Revised at the org orchestrator's request on 2026-12-01 ("Revise MILE-382 for everystate"): the spec's transition tables come from the declared config with a test for agreement, `conform` runs in CI over revision logs and check reports, the evidence pins name the lifecycle code, and the spec sits in the engine class. | **structural** |
> | 2026-12-01 | Review fixes: the agent gate is pinned and driven where it runs (`harness/gate.rs`), the invariants read the declared tables apart from the modelled check, the revision-log and report traces are defined, and the waiver type is excluded. | **structural** |
> | 2026-12-01 | Review fixes from CodeRabbit on #685: the engine fixture commit does not depend on commit signing; a hook that exits with a failure is a refusal, not an allow; the fields `fix --apply` must keep (`Blocked-on`, `Realized-by`, the items) are read from disk before the fixture is rewritten; the second `fix --apply` of a pair always runs; the gate must refuse an agent's move exactly when it enters or leaves a gated status; the scripted bug must reach `Fixed` on the first run; an unreadable record directory fails the history check; `history-exceptions.txt` says a move dated before its type's transitions date is not listed. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; new capability with no adopter evidence. | **structural** |
