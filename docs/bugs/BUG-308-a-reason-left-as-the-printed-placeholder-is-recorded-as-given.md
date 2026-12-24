---
Stable-Id: 01MAJ4YFF6W4JQCPJKS8E2FN7J
Status: Open
Found-in: '`urzua supersede --apply`, run exactly as `next_action` prints it'
Realized-by:
Implements:
---
# 308 — A reason left as the printed placeholder is recorded as given

## What was wrong

A command that needs a reason prints it as a placeholder, such as `--reason '<who asked for it, in their words>'`.
Run as printed, the command accepts that text and records it in the revision row. For `urzua supersede` the reason
is the only trace that the maintainer asked for the replacement (`ADR-117`), so a row can look complete and say
nothing. The other commands that print a `--reason` placeholder take theirs the same way, from reading the code.

## Why nothing caught it

`next_action_inputs` tells a caller which words to replace, and the tests replace them. None runs a command with the
placeholder left in.

## References

- `docs/reference/commands.md`: `next_action_inputs`.
- `ADR-117`: the reason and the identity are the trace.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Open`. **Why:** found by the independent review of pull request 924. | **structural** |
