---
Stable-Id: 01M8SQ7N57N7M0FQAE1XMQH7J4
Status: Open
Found-in: "CodeRabbit's review of the MILE-382 lifecycle model on pull request 685 (continued as 693): the gate invariants check only prohibited agent moves"
Realized-by:
---
# 250 — The lifecycle model has no invariant that the agent gate allows a move that enters or leaves no gated status

## What was wrong

`rust/crates/urzua-cli/tests/lifecycle/Lifecycle.tla` checks the agent gate one way only.
`AgentNeverGated` and `AgentNeverLeavesGate` fail when an agent's applied move enters or leaves a
status in `Gated`, but nothing fails when `AgentRefused` refuses a move that touches no gated status.
A refused attempt applies no move, so it never appears in `last`; if the modelled gate began refusing
an agent's `rfc` move from `Draft` to `Discussion`, every invariant would still hold and the
reachability witnesses would still be met through the maintainer.

## Why nothing caught it

Section 3 of the model states that each invariant reads the declared tables and never a modelled
check. A both-way invariant would compare `AgentRefused` with `Gated`, reading the modelled check it is
meant to judge, so writing it needs a design call on that layering rule (or on recording refused
attempts in the state). The engine side covers the case: `scripted_run` in
`rust/crates/urzua-cli/tests/lifecycle_conform.rs` asserts that an agent moves an `rfc` from `Draft` to
`Discussion`, through `lifecycle_engine_runs_conform`; the model itself does not.

## References

- CodeRabbit, https://github.com/urzuahq/urzua/pull/685#discussion_r4751472896 (`Lifecycle.tla`, `AgentNeverGated` and `AgentNeverLeavesGate`).
- `rust/crates/urzua-cli/tests/lifecycle/Lifecycle.tla`: `AgentRefused`, `Gated`, section 3.
- `rust/crates/urzua-cli/tests/lifecycle_conform.rs`: `scripted_run`, `lifecycle_engine_runs_conform`.
- `ADR-89` section 4 and its amendment of 2026-11-14; `MILE-382`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** filed from CodeRabbit's review of `MILE-382` (pull request 685, continued as 693); the invariant needs a design call on the model's rule that invariants never read a modelled check. | **structural** |
