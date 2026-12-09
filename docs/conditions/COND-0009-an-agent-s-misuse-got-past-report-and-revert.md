---
Stable-Id: 01M9DE17J3TWPQ3HHZH0DWHKFP
Status: Open
---
# COND-0009 — An agent's misuse got past report and revert

## Signal

Met when a record in this repository (a `bug`, or an amendment to `ADR-89`) documents an act by an
agent that changed a protected path, a decided `Status` or a gate, and that the post-command check,
`urzua check` and the pull request's merge gate all failed to surface before it merged or was
published. Whoever finds it files that record; `Met-by` names it. An act that was reported and
reverted does not meet it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Open`, for `RFC-56`, which proposes that `MILE-277`, `MILE-216` and `MILE-389` wait on this evidence. **Why:** the maintainer's input relayed by central on 2026-12-09, "is it actually a risk?". | **structural** |
