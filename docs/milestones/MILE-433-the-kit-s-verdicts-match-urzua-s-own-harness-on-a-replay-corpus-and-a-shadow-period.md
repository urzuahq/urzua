---
Stable-Id: 01M9X7ECCT5SG2NXWZQMHSQ7X4
Status: Planned
Phase: '2'
Track: harness
Blocked-on: —
Implements: ADR-109
Depends-on: MILE-431, MILE-432
Priority: P2
---
# 433 — The kit's verdicts match urzua's own harness on a replay corpus and a shadow period

## What

The kit's verdicts are shown equal to urzua's own harness: the moved tests pass with their assertions unchanged against the kit plus `urzua judge`, a replay corpus is diffed through the old and the new hook, and a local shadow runs for five working days.

## Why

Replacing the hook that guards this repository's protected paths is only safe when the new one is shown to agree with the old, including on what it refuses. The exit criterion in the plan is zero unexplained diffs and five working days of shadow with no diffs. The shadow hook goes in each developer's untracked `.claude/settings.local.json`, so no protected file changes. The plan assumes Applies are slow from 12-24 to 01-02, so the replay lands before the holidays and the shadow runs through them.

The maintainer, decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."

## Done means

- The moved `harness_*` tests pass against the kit plus `urzua judge` with their assertions byte-identical to the originals, shown by a diff of the test files and the CI run.
- A replay corpus sends the same payload through the old and the new hook and diffs the neutral verdict and the host output; its three sources are the captured test payloads, requests generated over acceptance corpora a to aw, and this repository's last 500 record commits.
- The replay runs in the kit's CI and reports the count of payloads examined, so an empty corpus is not a pass.
- Every diff the replay finds is either fixed or recorded with its explanation; the count of unexplained diffs is zero.
- A shadow hook run for five working days over the developers' sessions shows no diffs, with the number of judged edits reported. — waived: scope-changed-by-decision -- unmet as written: the shadow was ended on its second day by the maintainer in chat on 2026-12-30, relayed by central: "Switch to harness kit now why wait"; the 2026-12-30 revision row has its counts
- The shadow is installed only through each developer's untracked `.claude/settings.local.json`, shown by `git status` clean of protected paths.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial record, `Status: Planned`. **Why:** filed from the harness extraction plan of 2026-12-15 (phase 0b), approved in decision 3885 (quoted above); `MILE-434` waits on it; planned work, not built. | **structural** |
> | 2026-12-15 | `Implements` corrected to `ADR-109`; `Status` unchanged. **Why:** the independent review of the phase 0b pull request found `Implements: MILE-395` wrong, since `SPEC-6` has `Implements` name the decision a milestone realizes; the ordering is in `Depends-on`, and milestones declare no `Parent` field. | **structural** |
> | 2026-12-30 | The five-day shadow ends early and its item is waived; the other items keep their text. **What happened:** a replay sent 15,795 edits from the history of seven urzuahq repositories through `urzua judge` by the kit and through urzua's own hook, and a second run with a program that can be repeated compared 16,969; no decision or note differed in either (urzuahq/agent-harness-kit, `docs/evidence/replay-2026-12-30.md`; the second run is on its branch `known-limit-late-change`, pull request 4). Four checks were made in a real Claude Code session on 2026-12-30 (`docs/evidence/live-session-2026-12-30.md` on that branch). The shadow logged 454 edits on 2026-12-29 and 2026-12-30: 449 equal, 5 with no result within its 9 seconds, none different. **Item by item:** 1 is met: the nine moved test files hold no assertion line that the originals here lack, and the kit's CI is green at 5f4a5bcc. 2 is open in one of its three sources: the captured payloads and the last 500 record commits are replayed, requests generated over acceptance corpora a to aw are not. 3 is met. 4 is met: only the wording of refusals differs, and that is recorded there. 5 is waived. 6 is open as written: the shadow was put in the developer's user settings, not in `.claude/settings.local.json`; no file of this repository was changed for it. **Why:** the maintainer's decision 6848 on 2026-12-30 (status page): "(A) The replay counts, finish as planned", which let the five days run until 3 January; and later the same day in chat, relayed by central: "Switch to harness kit now why wait". The later words replace that part of decision 6848: the five days are not waited for. That the replay counts still stands. | **structural** |
