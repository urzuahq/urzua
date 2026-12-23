---
Stable-Id: 01M9X81SMX0R17KBNTB5AX9MPV
Status: Planned
Phase: '2'
Track: harness
Blocked-on: MILE-395, the 0.6.0 removal that ships the tombstone
Implements: ADR-109
Depends-on: MILE-395
Priority: P3
---
# 437 — The tombstone is removed in 0.7

## What

The hidden tombstone that 0.6.0 leaves for `urzua harness ...` is removed in 0.7, so the old command line stops existing one minor release after it was removed.

## Why

The tombstone exists for one minor release so a leftover hook entry gets a valid, explanatory output instead of a failure. Central's answer 3 on 2026-12-15: "Yes to a tombstone for one minor release, saying 'moved, run agent-harness-kit install'". It must then go, or the harness subcommands never leave urzua.

## Done means

- In 0.7 `urzua harness ...` is an unknown command, shown by a binary test.
- `urzua doctor` still reports a leftover hook entry that calls `urzua harness`.
- The changelog of 0.7 says the tombstone is gone.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial record, `Status: Planned`. **Why:** the tombstone's removal was split out of `MILE-434` after the independent review of the phase 0b pull request found that `MILE-395` could not depend on a milestone whose Done means came after it; the plan was approved in decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things." | **structural** |
> | 2026-12-23 | Retitled: the tombstone ships in 0.6.0 and goes in 0.7, not 0.5.0 and 0.6; `Status` unchanged. **Why:** the release published as 0.5.0 on 2026-12-23 took the minor bump for the removal of `hooks.on_not_run` (`ADR-114`) and still carries `urzua harness`, so the release that removes the harness is the next minor; the order and the one minor release between them are unchanged. | **structural** |
