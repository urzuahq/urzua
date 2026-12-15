---
Stable-Id: 01M9E290B8M9E7WF1MDZ2K1YYC
Status: Planned
Phase: '2'
Track: harness
Implements: RFC-56
Blocked-on: "MILE-395, held: refile in agent-harness-kit and drop here"
Depends-on: MILE-395
Priority: P3
---
# 411 — harness status counts how often each guard fired

## What

`urzua harness status` reports, for each guard the harness runs, how many times it refused an edit
and how many times it reported a change after a command, over the session log it already keeps.

## Why

`RFC-56` sizes each guardrail by the damage it prevents and the time to detect and undo it. Without a
count of how often each guard fires, that sizing can only be argued, not measured. The maintainer
answered `RFC-56`'s open question on this in decision 2129 (org status page, 2026-12-09): "a: yes,
file a milestone".

## Done means

- `urzua harness status` lists each guard with its count of refusals and of after-command reports, and a fixture session that triggers one refusal and one report shows each count as 1.
- A guard that never fired is listed with a count of 0, not left out, so a quiet guard is distinguishable from one that did not run.
- `docs/reference/agent-harness.md` documents the counts and where they are read from.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Planned`. **Why:** decision 2129 (org status page, 2026-12-09), the maintainer's answer to `RFC-56`'s open question: "a: yes, file a milestone". | **structural** |
> | 2026-12-15 | `Blocked-on` set to hold this on `MILE-395`; `Status` unchanged. **Why:** the harness is moving to agent-harness-kit and new harness features in urzua are frozen except fixes (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."); this item is refiled in the kit once it exists, then dropped here. | **structural** |
> | 2026-12-15 | `Blocked-on` rewritten to lead with `MILE-395`; `Status` unchanged. **Why:** the previous wording put prose before the ID, so the tool parsed no edge and the hold was invisible to `urzua graph` and `urzua roadmap` (filed as `BUG-290`). | **structural** |
> | 2026-12-15 | `Depends-on: MILE-395` added, `Blocked-on` explanation kept; `Status` unchanged. **Why:** this item only waits for the kit (refile there, or moot once the kit installs its own files), and `SPEC-6` puts a wait in `Depends-on`, so it leaves the ready set under the freeze on new harness features in urzua (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."). | **structural** |
