---
Stable-Id: 01M9VGE9N16RTCK6R20X8SJV73
Status: Open
Found-in: 'reading the engine against ADR-114 item 2, after a question on on_unjudged, 2026-12-15'
Realized-by:
Implements:
---
# 289 — protected-paths defaults to on_unjudged deny although ADR-114 made the default allow

## What was wrong

`ADR-114` (Accepted) item 2 is headed "`on_unjudged` defaults to allow for edits, and to deny for a gated
status move", and says "`protected-paths` changes to `on_unjudged: allow` with a report". Its Context
names the same re-weighing: "the default becomes report-and-allow for edits, and stays deny for a move to
a gated status". `ADR-89`'s amendment of 2026-12-09 repeats it.

The engine still defaults `protected-paths` to deny:

- `rust/crates/urzua-core/src/harness.rs`, `GUARDRAILS`: `protected-paths` has
  `default_on_unjudged: OnUnjudged::Deny`, and the test `on_unjudged_defaults_by_guardrail` asserts it.
- `rust/crates/urzua-cli/src/harness/run/unjudged.rs`, `open`: the hook's fallback when the engine gives
  no verdict reads an unset `on_unjudged` on `protected-paths` as deny (`rule("protected-paths", false)`).
- `SPEC-3` still documents `deny` as the default for `acceptance` and `protected-paths`.

A repository that enables `protected-paths` without writing `on_unjudged` therefore gets an agent's
unjudged edit refused, which `ADR-114` decided against. This repository is not affected only because its
own `.urzua/config.yaml` sets `on_unjudged: allow` explicitly, which is how the change was delivered.

## Why nothing caught it

`ADR-114`'s Consequences list the configuration change (`on_unjudged` for `protected-paths` in this
repository's `.urzua/config.yaml`) but not the engine default, so the delivery changed the one
configuration that was read and left the default. No test pins the default to a decision, and this
repository's explicit setting hides the default from every check run here.

## References

- `ADR-114` item 2, and the `ADR-89` amendment of 2026-12-09.
- `rust/crates/urzua-core/src/harness.rs` (`GUARDRAILS`, `on_unjudged_defaults_by_guardrail`).
- `rust/crates/urzua-cli/src/harness/run/unjudged.rs` (`open`).
- `SPEC-3`, the `guardrails` entry under `harness`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Filed `Open`. **Why:** central asked for the `ADR-114` item 2 discrepancy to be checked and filed as a bug if the record or the engine is wrong; the engine is. | **structural** |
