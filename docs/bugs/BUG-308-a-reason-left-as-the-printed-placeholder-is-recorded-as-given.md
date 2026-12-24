---
Stable-Id: 01MAJ4YFF6W4JQCPJKS8E2FN7J
Status: Fixed
Found-in: '`urzua supersede --apply`, run exactly as `next_action` prints it'
Realized-by: test:rust/crates/urzua-cli/tests/record_writes_integration.rs#a_command_run_with_its_placeholder_left_in_is_refused@sha256:a8541a6dcfab5beda1f660a627a81c9a067abd4d9988cdc328f13d687c92cfc3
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
> | 2026-12-23 | Set `Fixed`. The printed placeholders come from one list, and a `--reason`, `--by`, `--name` or title that is still one of them is a usage error. **Why:** the reason is the only trace that a person asked. | **structural** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/record_writes_integration.rs#a_command_run_with_its_placeholder_left_in_is_refused@sha256:a8541a6dcfab Reason: Each test failed against main's binary and passes with the fix; it covers every command that writes into a record **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
