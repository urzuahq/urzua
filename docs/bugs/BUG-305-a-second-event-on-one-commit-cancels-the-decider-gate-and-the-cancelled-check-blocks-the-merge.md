---
Stable-Id: 01MAHY1QHMW8NWDWRNE9N2AQ0Q
Status: Fixed
Found-in: 'pull request 920, approved 16 seconds after its decider gate started, on 2026-12-23'
Realized-by: code:.github/workflows/decider.yml@sha256:c60f2460cb54fbf206c151a46fcb2e8447835988385aa922e83545a40e1591ff, test:rust/crates/urzua-cli/tests/decider_workflow_integration.rs#no_run_of_the_decider_gate_cancels_another@sha256:5c630993873e5673dd0a8be7f26b4decc3274169ad6e6a1fc3e95b67fe1f2ada
Implements:
---
# 305 — A second event on one commit cancels the decider gate, and the cancelled check blocks the merge

## What was wrong

The decider gate runs on a push and on a review. Both runs shared a concurrency group for the head commit and
cancelled one another. When a review arrived while the push's run was going, the review's run cancelled it and
passed. GitHub kept the cancelled check on the commit and counted the required check as failed, so an approved
pull request with everything green could not merge until someone re-ran the cancelled run. A push to an
approved pull request did the same, because it also dismisses the approval.

## Why nothing caught it

The group was written so that "a later event on the same head replaces the earlier run". GitHub does not
replace a check from another workflow run: each keeps its own. `BUG-222` had found the same thing in `ci.yml`,
and the fix there was not carried to this workflow.

## The fix

Every run has a group of its own, so none cancels another. A shared group without cancelling is not enough:
GitHub keeps one waiting run per group and cancels an older one that waits. Each run reads the approvals near
its end, so an approval that arrives while the push's run builds is seen by both runs.

A run that finishes red before the approval still has to be re-run, as before. An approval withdrawn while a
run is going leaves a green check beside the red one its dismissal starts, and the red one blocks the merge.

## References

- `.github/workflows/decider.yml`: the job's `concurrency`.
- `BUG-222`: the same defect in `ci.yml`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Fixed`, with its test in `Realized-by`. **Why:** pull request 920 stayed blocked for an hour after the maintainer approved it, with every check green. | **structural** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 1 file-level, 1 scoped. Evidence: code:.github/workflows/decider.yml@sha256:c60f2460cb54, test:rust/crates/urzua-cli/tests/decider_workflow_integration.rs#no_run_of_the_decider_gate_cancels_another@sha256:5c630993873e Reason: the workflow gives every run its own group; the test fails on the previous workflow **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
