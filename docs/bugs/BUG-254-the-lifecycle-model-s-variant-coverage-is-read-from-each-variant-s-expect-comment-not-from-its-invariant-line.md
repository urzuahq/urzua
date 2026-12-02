---
Stable-Id: 01M8TR1Q7RFXRXB2P4CQPFWDV2
Status: Open
Found-in: "An independent review of pull request 693 (MILE-382 lifecycle model) at e4995e8b, 2026-12-01"
Realized-by:
---
# 254 — The lifecycle model's variant coverage is read from each variant's expect comment, not from its INVARIANT line

## What was wrong

`lifecycle_model.rs` in `rust/crates/urzua-cli/tests/` runs each broken model variant under `tests/lifecycle/broken/` and records which invariant it proves is checked. For a variant expected to fail (exit 12) it asserts the failing invariant's name. For the two variants expected to pass (exit 0, `check-drops-move` and `frozen`), the invariant it counts as covered comes from the variant's `\* expect:` comment, not from the `INVARIANT` line the checker actually ran. Changing such a variant's `INVARIANT` to something trivially true still passes and still counts `NotReached` or `NoCleanSuccess` as covered. Both files are consistent today.

## Why nothing caught it

The expected value is read from the same file as the thing under test, in a comment the checker never reads, so the coverage list cannot disagree with itself. This is the class AGENTS.md names under "Verify before trusting": an expectation derived from the same source as the result.

## References

- `rust/crates/urzua-cli/tests/lifecycle_model.rs`: `expectation(&read(cfg))` and the `caught` set built from it.
- `rust/crates/urzua-cli/tests/lifecycle/broken/check-drops-move.cfg`, `frozen.cfg`.
- `MILE-382`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** found by an independent review of pull request 693 before it merged, and confirmed against the code; the fix needs a design call, so it is filed rather than fixed in place. | **structural** |
