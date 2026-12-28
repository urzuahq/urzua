---
Stable-Id: 01M9ZY7PQNCQEGCETKFE23BW7C
Status: Fixed
Found-in: "Merges of #876 (head a4eedda) and #882 (head 88dfb51) to main on 2026-12-16, both with ci red"
Realized-by: code:.github/workflows/decider.yml@sha256:c60f2460cb54fbf206c151a46fcb2e8447835988385aa922e83545a40e1591ff, test:.github/scripts/decider-gate.test.sh@sha256:3c18af6d5f3755c7475bd0014d0c58acb9563c9e43265ff780d9c5ec906eb2d9, test:.github/actions/urzua-gate/test.sh@sha256:f5af91596a809d0d7b6b8d1ac8d779f7dbf3daa2e15468ac52da5712d4f599f1
Implements:
---
# 295 — an admin bypass merges past real test failures because decider failures share the required ci check

## What was wrong

`main`'s `release` ruleset requires one check, `ci`, the aggregate job of `.github/workflows/ci.yml`.
Two kinds of failure turn it red: a failed build or test, and `diff.decider-required` (an agent-authored
pull request that changes a protected path, waiting for the maintainer's approval on its head). The
rule fails `ci` twice over, through the `authority-base` job (`authority gate (base branch build)`) and
through the records gate in `checks.yml`, whose `check --base` runs every rule.

A decider failure is expected on every such pull request until a person approves it, so those pull
requests are merged through the ruleset's organization-admin bypass. The bypass does not know why `ci`
is red. #876 merged on 2026-12-16 with its head `a4eedda` red on `rust / test (ubuntu-latest, 1/3)`,
`2/3` and `3/3`, the records gate, `changeset required` and the authority gate; #882 merged the same day
with its head `88dfb51` red on `rust / test (ubuntu-latest, 1/3)` and `changeset required`. Main went
red after #876 (`BUG-294`).

## Why nothing caught it

One required check carried two verdicts: "the code is broken", which nobody may override, and "a
person has not approved yet", which the person overrides by approving. With only `ci` required, the
second could be cleared only by the bypass, and the bypass clears the first with it. Nothing reported
which verdict a red `ci` carried.

## References

- The fix moves `diff.decider-required` to its own required check, `decider gate` (the
  `decider` workflow), judged as before by the base branch's build (`BUG-265`), re-run
  when a review is submitted or dismissed. `ci` drops `authority-base`, and the records gate skips the
  rule (`skip-rules` on the gate action). The ruleset then requires `ci` and `decider gate` and loses
  its bypass; the ruleset is the maintainer's to change.
- `.github/scripts/decider-gate.test.sh` runs `actors.sh` and `base-authority-gate.sh` with a real build
  over this repository: an agent's protected-path change fails with no approval, passes with the
  decider's approval of the head, and fails again after a later push.
- `SPEC-20` describes the check.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-16 | Filed `Open`. The workflow half of the fix is a patch the maintainer applies (`.github/workflows` is refused to agents); `Realized-by` is set once it lands. | structural |
> | 2026-12-16 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: code:.github/workflows/decider.yml@sha256:c928a5592755, test:.github/scripts/decider-gate.test.sh@sha256:2c0cce0e2dad, test:.github/actions/urzua-gate/test.sh@sha256:bdf072195e2b Reason: the decider gate workflow and the tests that prove the fix: decider-gate.test.sh over a real build, and the action's skip-rules cases **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-16 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-22 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/scripts/decider-gate.test.sh` 2c0cce0e2dad -> 3c18af6d5f37. Reason: decider-gate.test.sh plants its change in publish-release.yml instead of ci.yml, because decision 4104 (pull request 888) took ci.yml off the gated paths; the six cases and what they assert are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/decider.yml` c928a5592755 -> c60f2460cb54. Reason: decider.yml: only the job's concurrency changed, each run now has a group of its own (BUG-305); the gate stays a required check separate from ci **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` bdf072195e2b -> 0cea617c1ea1. Reason: the gate action passes the base branch as refs/remotes/origin/<branch> instead of origin/<branch>: run-check.sh and action.yml, the name test.sh expects, and ci.md where it quotes the command; the steps, inputs and results these records describe are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` 0cea617c1ea1 -> f5af91596a80. Reason: test.sh: cases for the as-of input added; the existing cases are unchanged (BUG-326). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
