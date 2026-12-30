---
Stable-Id: 01M85B7YFF7ATC30EKAN8RYKGW
Status: Fixed
Found-in: 'reviewing ci.yml: workflow_dispatch is a trigger, the changeset job runs on pull_request only and the gate allows it to skip on every other event'
Realized-by: code:.github/workflows/ci.yml@sha256:a023f610d5389bf006b9223becef574c5b13f6f6907ddf1c92f0ff8cb90aea02
---
# 223 — A manual ci run on a pull request branch lands in its own concurrency group and can leave a green ci over a failed changeset gate

## What was wrong

`.github/workflows/ci.yml` lists `workflow_dispatch:` (line 18). The `changeset` job runs only when
`github.event_name == 'pull_request'` (line 42) and the `ci` gate sets `ALLOW_SKIPPED` to `changeset` for
every other event (line 198), so a manual run skips the changeset gate and passes.

A manual run on a pull request's branch has `github.ref` `refs/heads/<branch>`, while the pull request's own
run has `refs/pull/<n>/merge`. The two land in different concurrency groups (line 21), so they run side by
side and neither cancels the other. Both attach a check named `ci` to the same head commit. If the manual run
finishes last, the commit carries a green `ci` on top of a pull request run whose `changeset` gate failed, and
the required check no longer says the gate failed. The only use of the trigger found in the repository is
`docs/specs/SPEC-20-ci-cd-pipeline.md` line 28, which lists it; nothing documents when to dispatch the workflow.

## Why nothing caught it

`ALLOW_SKIPPED` was written to let `changeset` skip where it does not exist (`push`, `merge_group`), and
`workflow_dispatch` was listed without asking whether a run on a branch with an open pull request is such a
place. It is not: the pull request exists and the gate that was skipped is the one it needs.

## The workflow edit (the maintainer's to apply; `.github/workflows` is a protected path)

In `.github/workflows/ci.yml`, replace the `on:` and `concurrency:` blocks (lines 12-23) with:

```yaml
on:
  pull_request:
    types: [opened, synchronize, reopened, labeled, unlabeled]
  merge_group:
  push:
    branches: [main]

concurrency:
  group: ci-${{ github.workflow }}-${{ github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' && github.event.action == 'synchronize' }}
```

Its cost: a label added while a run is in progress now starts a second full run instead of cancelling the
first, and changing a pull request's base branch starts no run, because `edited` is gone and `changeset`
diffs against `github.event.pull_request.base.ref`. Also change alongside it, in the same PR:

- The comment above `on:` (lines 4-11) says the types are the default set plus `labeled`/`unlabeled`; it must
  say `edited` is not listed and why, and that there is no `workflow_dispatch`. Its claim that the label-then-run
  correction relies on a `labeled` event still reads correctly.
- The comment above `cancel-in-progress` (line 22) must say that only a new commit on a pull request cancels a
  run, so a second event for the same commit never does.
- `ALLOW_SKIPPED` (line 198) needs no change: with the dispatch trigger gone, `github.event_name != 'pull_request'`
  is true only for `push` and `merge_group`, where `changeset` does not exist. The comment above the `ci` job
  (lines 180-183) still reads correctly.
- `docs/specs/SPEC-20-ci-cd-pipeline.md`: lines 27-30 list `edited` and `workflow_dispatch` and describe the
  concurrency group, and lines 104-105 say a run is cancelled "on a PR title or body edit (`edited`)". Both
  change with a `Version` bump and a revision-log row, and the `Realized-by` pin on `ci.yml` is re-pinned
  after reading the diff (`AGENTS.md`, "Re-pinning evidence").
- A caveat not checked on GitHub: with `cancel-in-progress` false, a third run queued while one runs and one
  waits replaces the waiting run, which is cancelled before it starts. Whether that leaves a failed required
  `ci` is unverified; if it does, a group key that includes the event action for non-`synchronize` runs avoids it.

## References

- `.github/workflows/ci.yml` (lines 18, 21, 42, 198), `docs/specs/SPEC-20-ci-cd-pipeline.md` (line 28), `BUG-222`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-24 | `Status` set to Fixed: `ci.yml` drops `workflow_dispatch`, so no manual run can post a `ci` over a pull request's changeset gate; `Realized-by` pins the workflow. **Why:** the fix landed in the pull request that carries this row. | **substantive** |
> | 2026-11-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: .github/workflows/ci.yml@sha256:d7e1bf9840e8 Reason: ci.yml: the pull_request types drop edited, workflow_dispatch is removed, and cancel-in-progress is true only for a pull_request synchronize event; this is the fix the record describes **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-11-28 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d7e1bf9840e8 -> a3d931b50eb4. Reason: ci.yml: the concurrency group is per commit on a push to main (github.sha) and stays per ref otherwise, with a two-line comment saying why; on:, cancel-in-progress, permissions and every job are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` a3d931b50eb4 -> 15b503e22758. Reason: Read the diff of each pinned workflow; no step's behaviour changes. checks.yml: the test and acceptance steps pass matrix.shard to ci-tests.sh through env SHARD instead of an inline expression. ci.yml: the changeset job passes the base ref, pull request number and repository through env instead of inline expressions, and the release-invariants checkout sets persist-credentials: false. publish-release.yml: matrix.target reaches the install, build and package steps through env TARGET, and the build and upload jobs gain timeout-minutes 20 and 5. All for platform workflow-lint R4. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 15b503e22758 -> 8d213fec3d19. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 8d213fec3d19 -> 4ef37910a5fc. Reason: ci.yml adds the authority-base job (builds the base branch's urzua and judges diff.decider-required and the record-reading rules with the base config) and makes ci need it, allowing it to skip only on push; the existing jobs, triggers, concurrency and changeset gate this record cites are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 4ef37910a5fc -> 675acc9288ee. Reason: ci.yml (platform v0.11.0, 736dd7eb): the workflow-level concurrency group becomes a per-job group (workflow, job, matrix index, pull request number or commit) still cancelled only by a pull-request synchronize; a changes job (platform changes unit, full history, plus a step that forces the full lane for any path outside rust/crates/<package>/) feeds checks.yml's mode and packages and is a need of ci; changeset and workflow-lint use the v0.11.0 units; the triggers (opened, synchronize, reopened, labeled, unlabeled, merge_group, push to main, no workflow_dispatch), the changeset gate's live label read, authority-base and the ci aggregate's allow-skipped are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 675acc9288ee -> 98390948ea89. Reason: ci.yml: each job-level concurrency group names its job literally instead of github.job, which is empty in a job-level group and put every job of a run in one group so they cancelled each other, with the header comment saying so; triggers, jobs, the changeset gate and the ci aggregate are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 98390948ea89 -> 31e4ea715791. Reason: ci.yml: the pull_request types return to opened, synchronize, reopened and every job's cancel-in-progress to github.event_name == 'pull_request', both required by platform v0.11.0's workflow lint (RFC-1 R2), with the header comment saying a later label takes effect on a re-run (BUG-15, BUG-34); no job, step or gate changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 31e4ea715791 -> 0a3b3814accd. Reason: ci.yml and checks.yml: every urzuahq/platform reference (changes, changeset, workflow-lint and ci-gate in ci.yml; rust.yml, install-knope and ci-gate in checks.yml) moves from v0.11.0 (736dd7eb) to v0.11.1 (9682b81b), whose only changes to these units are rust.yml's lint, build, shards and test jobs spelling their job in their concurrency groups instead of the empty github.job (so they no longer cancel each other) and workflow-lint's R2.no-github-job and spelled-out-job-id checks, which this repository's workflows pass; no input, output, job, step or gate in either file changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0a3b3814accd -> 0e38f4632eef. Reason: ci.yml gains a homebrew-formula job (checkout, then make homebrew-formula-test) and lists it in the ci job's needs; no other job changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0e38f4632eef -> f6abad180727. Reason: ci.yml: the authority-base job (the base branch build judging diff.decider-required) is removed and dropped from the ci job's needs and allow-skipped list; the decider gate is now its own required check in decider.yml **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0e38f4632eef -> e6ff7b6bd493. Reason: ci.yml gained the test-changed-script job (runs scripts/test-changed-test.sh) and its entry in the ci job's needs list, and main's homebrew-formula job landed; the pinned gate and concurrency logic is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-22 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `.github/workflows/ci.yml` (Realized-by) e6ff7b6bd493 and f6abad180727 -> ba50a67ea0be; the new hash is the merged file's, which is the pinned file as merged by hand in the working tree, because git could not merge the two re-pinned commits of it automatically. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` ba50a67ea0be -> 949b97b74ac3. Reason: ci.yml: the gate (pinned release) job passes as-of 2026-11-20 and its comment says why; no other job, trigger or step changed (BUG-326). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 949b97b74ac3 -> a023f610d538. Reason: checks.yml, ci.yml and full.yml: only the platform SHA moved, v0.11.1 (agent-cli-contract v0.11.2) to v0.11.8; no job, trigger, step or input changed. The final gate is stricter by one case, a pull request into a branch other than the default one. What this record claims of the file still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
