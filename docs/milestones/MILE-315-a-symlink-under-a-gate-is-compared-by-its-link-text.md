---
Stable-Id: 01M7K8KXPPA3MSZ7NNSGTHC1E3
Status: Planned
Phase: '1'
Track: integrations
Blocked-on: "MILE-395, held: fix in urzua only if it corrects a defect in shipped behaviour, otherwise it waits for the kit"
Priority: P3
---
# 315 — A symlink under a gate is compared by its link text

## What

Hash a symlink by the text of its link in every place the harness compares protected paths, so that retargeting one is a change.

## Why

On 2026-11-16 a review reproduced, with the released binary, a dangling symlink under a protected path being retargeted and committed with nothing reported: an unreadable target hashes to the same placeholder before and after, so the comparison sees no change. A pull that retargets it is silent the same way.

## Done means

- Retargeting a symlink under a protected path, dangling or not, is reported by the post-command step, shown by a test of each.
- The edit hook and the session baseline hash a symlink the same way, shown by a test that the three agree.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-16 | Initial record, `Status: Planned`. **Why:** Found on 2026-11-16 by an independent review of a pull request; the maintainer said that day that friction and gaps met while using the tool are improvement points to file and fix. | **structural** |
> | 2026-12-15 | `Blocked-on` set to hold this on `MILE-395`; `Status` unchanged. **Why:** the harness is moving to agent-harness-kit and new harness features in urzua are frozen except fixes (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."); this item is built in urzua only if it corrects a defect in shipped behaviour (central's answer 5 on 2026-12-15: "315 and 424 count as fixes only if they correct a defect in shipped behaviour; otherwise they wait for the kit."), otherwise built in the kit. | **structural** |
> | 2026-12-15 | `Blocked-on` rewritten to lead with `MILE-395`; `Status` unchanged. **Why:** the previous wording put prose before the ID, so the tool parsed no edge and the hold was invisible to `urzua graph` and `urzua roadmap` (filed as `BUG-290`). | **structural** |
> | 2026-12-15 | Deliberately no `Depends-on: MILE-395`; `Status` unchanged. **Why:** it can be fixed in urzua if it corrects a defect in shipped behaviour, so the kit is not what it waits for; the hold stays an explanatory `Blocked-on` edge (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."). | **structural** |
