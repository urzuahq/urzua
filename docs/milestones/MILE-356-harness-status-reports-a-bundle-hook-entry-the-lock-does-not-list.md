---
Stable-Id: 01M82JQFE3N10A9C8PJA58AWVD
Status: Planned
Phase: '1'
Track: harness
Blocked-on: "MILE-395, held: refile in agent-harness-kit and drop here"
Depends-on: MILE-395
Priority: P3
---
# 356 — harness status reports a bundle hook entry the lock does not list

## What

`urzua harness status` reports a hook entry the current bundle wants that `.urzua/harness.lock` does not list, as it reports a locked entry that is not wired. Today `status_entries` (`rust/crates/urzua-cli/src/harness/mod.rs`) walks only the lock's entries, so a repository installed before a release that adds an entry (the two AskUserQuestion entries of `ADR-105`) shows nothing for it in `status`.

## Why

An independent review of #622 (the `MILE-354` branch) showed that `MILE-354`'s premise, that `status` already reports such an entry, was wrong; `MILE-354` made the session-start check report it. Making `status` report it changes the exit code and the outcome of a CI run for a repository with an older lock, which is a design call, so it is filed here rather than made in that PR.

## Done means

- In a repository whose lock predates a bundle hook entry that settings do not wire, `urzua harness status` reports that entry with a state that is not `ok`; shown by a binary test that fails without the change.
- An entry the lock does not list but settings already wire, a missing settings file, and a repository whose lock matches the bundle report nothing new; shown by binary tests.
- The decision on whether the new state changes `status`'s exit code is recorded in an ADR or in this milestone's revision log with the maintainer's quoted instruction.
- An entry the lock does not list but settings wire with an edited body (the handler word kept) is reported, by both `urzua harness status` and the session-start check (`hook_entry_problems`), as a locked entry edited the same way is ("hash differs"), by comparing it with the hash the bundle wants; shown by a binary test for each that fails without the change. Found in the independent reviews of #622 and #625.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-22 | Done-means item added: an entry the lock does not list but settings wire with an edited body gets no finding, in `harness status` or in the session-start check. **Why:** the independent review of #622 found it, and the review of #625 reproduced it in the session-start check. | **substantive** |
> | 2026-12-15 | `Blocked-on` set to hold this on `MILE-395`; `Status` unchanged. **Why:** the harness is moving to agent-harness-kit and new harness features in urzua are frozen except fixes (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."); this item is refiled in the kit once it exists, then dropped here. | **structural** |
> | 2026-12-15 | `Blocked-on` rewritten to lead with `MILE-395`; `Status` unchanged. **Why:** the previous wording put prose before the ID, so the tool parsed no edge and the hold was invisible to `urzua graph` and `urzua roadmap` (filed as `BUG-290`). | **structural** |
> | 2026-12-15 | `Depends-on: MILE-395` added, `Blocked-on` explanation kept; `Status` unchanged. **Why:** this item only waits for the kit (refile there, or moot once the kit installs its own files), and `SPEC-6` puts a wait in `Depends-on`, so it leaves the ready set under the freeze on new harness features in urzua (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."). | **structural** |
