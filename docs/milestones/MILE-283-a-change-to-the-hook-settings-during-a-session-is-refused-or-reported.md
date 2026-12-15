---
Stable-Id: 01M7GY8VHRGKFQPA9XACW1J1P3
Status: Planned
Phase: '1'
Track: accountability-identity
Blocked-on: "MILE-395, held: refile in agent-harness-kit and drop here"
Depends-on: MILE-395
Priority: P3
---
# 283 — A change to the hook settings during a session is refused or reported

## What

Use the agent host's configuration-change event, where it exists, to refuse or report an edit to the hook settings made in the middle of a session.

## Why

The harness research of 2026-11-16 compared the hook, approval, sandbox and audit features that current coding agents document and reports a hook event for configuration changes. The harness detects a changed translator by its hash, but only when the next hook runs.

## Done means

- A test shows a mid-session change to the installed hook settings is refused or reported at once on the Claude Code adapter, or the milestone records that the host does not behave as documented.
- The session-start check and this event agree on what counts as tampering.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-16 | Initial record, `Status: Planned`. **Why:** Filed from the harness research of 2026-11-16, which the maintainer asked for that day. | **structural** |
> | 2026-12-15 | `Blocked-on` set to hold this on `MILE-395`; `Status` unchanged. **Why:** the harness is moving to agent-harness-kit and new harness features in urzua are frozen except fixes (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."); this item is refiled in the kit once it exists, then dropped here. | **structural** |
> | 2026-12-15 | `Blocked-on` rewritten to lead with `MILE-395`; `Status` unchanged. **Why:** the previous wording put prose before the ID, so the tool parsed no edge and the hold was invisible to `urzua graph` and `urzua roadmap` (filed as `BUG-290`). | **structural** |
> | 2026-12-15 | `Depends-on: MILE-395` added, `Blocked-on` explanation kept; `Status` unchanged. **Why:** this item only waits for the kit (refile there, or moot once the kit installs its own files), and `SPEC-6` puts a wait in `Depends-on`, so it leaves the ready set under the freeze on new harness features in urzua (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."). | **structural** |
