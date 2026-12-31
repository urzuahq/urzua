---
Stable-Id: 01M8STS44NNEE0YVZ6EQJH6FNG
Status: Planned
Phase: '2'
Track: harness
Blocked-on: MILE-434, the deprecation release that must precede removal
Implements: ADR-109
Depends-on: MILE-392, MILE-434
Priority: P3
---
# 395 — The harness moves to agent-harness-kit and urzua drops its harness commands

## What

The harness leaves urzua for agent-harness-kit, and urzua removes its `harness` subcommands once the kit serves this repository.

## Why

The plan's end state: one harness that calls garita, not a harness inside one of the tools it judges with.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- This repository's agent hooks run the agent-harness-kit harness, and a planted gated edit is still refused.
- `urzua harness` no longer exists, and the changelog names the replacement.
- In 0.6.0 `urzua harness ...` is hidden and returns a valid hook output saying the harness moved, "moved, run agent-harness-kit install", shown by a binary test; `MILE-437` removes it in 0.7.
- `urzua doctor` reports a leftover hook entry that still calls `urzua harness`, shown by a binary test; it keeps reporting it after `MILE-437` removes the tombstone.
- `ADR-89`, `SPEC-24`, `SPEC-19` and `SPEC-3` are amended for the move, each with a revision row.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; blocked externally, and a cross-repo migration rather than the adopter's linter. | **structural** |
> | 2026-12-15 | `Blocked-on` and `Depends-on` corrected; `Status` unchanged. **Why:** the old line said garita's judge query was not wired into the harness yet, but garita 0.4.0 already ships it; removal now waits on the move (`MILE-432`), parity (`MILE-433`) and the deprecation release (`MILE-434`), at least 7 days and 2 releases after it. The extraction plan was approved in decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things." | **structural** |
> | 2026-12-15 | Two Done-means items added: the 0.5.0 tombstone and the amendments of `ADR-89`, `SPEC-24`, `SPEC-19` and `SPEC-3`; `Status` unchanged. **Why:** the tombstone was approved in central's answer 3 on 2026-12-15: "Yes to a tombstone for one minor release, saying 'moved, run agent-harness-kit install'"; it belongs here, not in `MILE-434`, because it ships with this removal. The extraction plan was approved in decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things." | **structural** |
> | 2026-12-15 | One Done-means item added: `urzua doctor` reports leftover hook entries; `Status` unchanged. **Why:** the plan puts it with the removal, and it was cut from `MILE-434` when the tombstone moved here; `MILE-437` already expects `doctor` to keep reporting it. | **structural** |
> | 2026-12-23 | The removal ships in 0.6.0, not 0.5.0, and its tombstone goes in 0.7; `Status` unchanged. **Why:** the release published as 0.5.0 on 2026-12-23 took the minor bump for the removal of `hooks.on_not_run` (`ADR-114`) and still carries `urzua harness`, so the release that removes the harness is the next minor; the order and the one minor release between them are unchanged. | **structural** |
> | 2026-12-30 | This repository's edit hook runs agent-harness-kit 0.3.0 from the pull request that adds this row, with urzua's own hook command as its fallback; `status`, `install`, `update`, `doctor` and the session-start check know that exact entry (`SPEC-24` 0.81). `Status` unchanged. The first Done-means item is met in part: the hooks around a question, after a command and at session start are still urzua's. The other four are open. **Why:** the maintainer in chat on 2026-12-30, relayed by central: "Switch to harness kit now why wait". | **structural** |
