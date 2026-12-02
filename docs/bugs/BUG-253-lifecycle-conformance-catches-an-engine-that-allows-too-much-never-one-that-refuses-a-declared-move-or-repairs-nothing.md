---
Stable-Id: 01M8TR1P45Z8KH9528GS950PWY
Status: Open
Found-in: "An independent review of pull request 693 (MILE-382 lifecycle model) at e4995e8b, 2026-12-01"
Realized-by:
---
# 253 — Lifecycle conformance catches an engine that allows too much, never one that refuses a declared move or repairs nothing

## What was wrong

The conformance harness in `rust/crates/urzua-cli/tests/lifecycle_conform.rs` writes the engine's moves into a trace the model replays. A transition the engine's transition check refuses is counted (`refused by the transition check`) and dropped, never written to the trace, and a `fix --apply` that writes nothing logs no step. So the model only ever sees moves the engine made. An engine that wrongly refuses a declared move (for example a bug's `Fixed` to `Open`), or whose `fix --apply` writes nothing for a record the model would repair, still conforms, unless the small scripted run happens to assert that specific move.

## Why nothing caught it

Conformance was built to catch the engine allowing too much: every applied move is checked against the model. The opposite direction needs the refusals and non-repairs in the trace too, which the harness discards before the model sees them. `BUG-250` has the same one-way shape inside the model (the agent gate is checked only for moves it must refuse); two independent findings with one shape suggest fixing the mechanism once, by recording refused attempts and empty repairs as events both sides judge.

## References

- `rust/crates/urzua-cli/tests/lifecycle_conform.rs`: the `refused by the transition check` branch and the `moves.is_empty()` return in the fix step.
- `BUG-250`, the same shape in `Lifecycle.tla`.
- `MILE-382`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** found by an independent review of pull request 693 before it merged, and confirmed against the code; the fix needs a design call, so it is filed rather than fixed in place. | **structural** |
