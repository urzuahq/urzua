---
Stable-Id: 01M8SQ7Q3YM9B83MRXP846Q8B6
Status: Open
Found-in: "CodeRabbit's review of the MILE-382 lifecycle model on pull request 685 (continued as 693): nothing in the model requires fix to repair an applicable bug"
Realized-by:
---
# 251 — The lifecycle model has no invariant that fix moves a bug with delivered evidence from Open to Fixed

## What was wrong

`rust/crates/urzua-cli/tests/lifecycle/Lifecycle.tla` has no invariant that `fix --apply` moves an
`Open` bug whose `Realized-by` evidence is delivered to `Fixed`. If `FixedStatus` stopped repairing
it, the bug would stay `Open` on both runs: `FixIdempotent` still holds, `FixWritesDeclaredMoves` and
`FixNeverDowngrades` have no move to reject, and a clean `Fixed` witness is still reachable by filing a
bug already `Fixed` with evidence.

## Why nothing caught it

The fix invariants were written as safety checks on the moves `fix` makes, not as a requirement that
it makes the one `ADR-84` calls for. Stating that requirement means relating the declared evidence
to the computed repair, the same layering question as `BUG-250`: section 3 says an invariant reads the
declared tables and never a modelled check, so it needs a design call. The engine side covers the
case: `scripted_run` in `rust/crates/urzua-cli/tests/lifecycle_conform.rs` asserts the scripted bug is
`Fixed` after the first `fix --apply` and still `Fixed` after the second.

## References

- CodeRabbit, https://github.com/urzuahq/urzua/pull/685#discussion_r4751472909 (`Lifecycle.tla`, around `FixIdempotent`).
- `rust/crates/urzua-cli/tests/lifecycle/Lifecycle.tla`: `FixApply`, `FixedStatus`, `FixIdempotent`,
  `FixWritesDeclaredMoves`, `FixNeverDowngrades`.
- `rust/crates/urzua-cli/tests/lifecycle_conform.rs`: `scripted_run`.
- `ADR-84`, `ADR-96` section 2; `MILE-382`; `BUG-250`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** filed from CodeRabbit's review of `MILE-382` (pull request 685, continued as 693); the invariant needs the same design call as `BUG-250`. | **structural** |
