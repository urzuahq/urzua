---
Stable-Id: 01M85B7WGWK28WSPW2T9XQ9JA2
Status: Fixed
Found-in: 'reviewing the release flow: a release pull request merge was refused by the ruleset while the other run on the same commit was green'
Realized-by: code:.github/workflows/ci.yml@sha256:a023f610d5389bf006b9223becef574c5b13f6f6907ddf1c92f0ff8cb90aea02
---
# 222 — ci.yml cancels a same-commit sibling run on any event, leaving a failed required ci check

## What was wrong

`.github/workflows/ci.yml` starts on `pull_request` types `opened, synchronize, reopened, labeled, unlabeled,
edited` (line 14) and sets `cancel-in-progress: ${{ github.event_name != 'push' }}` (line 23) in a group
keyed on the ref (line 21). Two events for one commit (for example `opened` and then `labeled`, which the
release pull request gets from `gh pr edit release --add-label no-changeset` in `knope.toml`) start two runs
in one group, and the later run cancels the earlier. The cancelled run reports a failed required `ci`
check on that commit. The repository ruleset then refused the release pull request's merge while the other
run on the same commit was green; it took re-running the cancelled run to clear it. The repository's run
history shows two `pull_request` runs of `ci` for one release-branch commit started in the same minute.

The cancellation is wanted only when a new commit supersedes an old one. For a second event on the same commit
it destroys a run that was correct, and the label-correction design in the comment on lines 7-11 depends on a
`labeled` run existing beside the earlier one.

A gate that skips when cancelled is not a fix: GitHub counts a skipped required check as passing, so the
gate would then pass on a commit nobody checked.

## Why nothing caught it

The group and the cancel expression were written for superseding commits, and the `labeled` and `unlabeled`
types were added later (`BUG-15`) without asking what a second event for the same commit does to the first.
No test can exercise it, since it is GitHub's scheduler and not a script in this repository.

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

## Observation (2026-11-24): a third same-commit event may replace the pending run

A sibling repository was observed once with the case the caveat above leaves unchecked: a third event for one commit replaced the run waiting in the group. The replaced run showed `cancelled` with zero jobs and posted no `ci` check, and the head commit carried one green `ci`. This is one observation, not proof: it was not reproduced, and whether the missing check blocks a required-check ruleset is not shown here. It bears on the proposed edit, whose `cancel-in-progress` is false for every event but a new commit: with that edit, a third event can still replace the waiting run, so the group key that includes the event action (the fallback the caveat names) is worth deciding before the edit is applied.

## References

- `.github/workflows/ci.yml` (lines 12-23, 184-199), `knope.toml` (the `gh pr edit release --add-label no-changeset` step), `docs/specs/SPEC-20-ci-cd-pipeline.md`, `BUG-223`, `ADR-95`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-24 | Added the section `Observation (2026-11-24)`: one observation from a sibling repository of a third same-commit event replacing the pending run (cancelled, zero jobs, no `ci` check posted, head commit carrying one green `ci`). Nothing else changed and `Status` stays `Open`. **Why:** the earlier caveat said whether a replaced waiting run leaves a failed required `ci` was unverified; this is a first data point, and a single one. | **structural** |
> | 2026-11-24 | `Status` set to Fixed: `ci.yml` drops `edited` and sets `cancel-in-progress` true only for a `synchronize` event on a pull request, so a second event for one commit no longer cancels a correct run; `Realized-by` pins the workflow. The third-same-commit-event caveat (a replaced waiting run) remains unverified and is not resolved by this change. **Why:** the fix landed in the pull request that carries this row. | **substantive** |
> | 2026-11-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: .github/workflows/ci.yml@sha256:d7e1bf9840e8 Reason: ci.yml: the pull_request types drop edited, workflow_dispatch is removed, and cancel-in-progress is true only for a pull_request synchronize event; this is the fix the record describes **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-11-24 | Pointed to `BUG-226`, which records the open third-event case from the caveat and the observation above (a replaced waiting run; whether it leaves a missing or failed required `ci` is unverified) and the remedies it names. Nothing else changed. **Why:** the observation said the fallback group key was worth deciding before the edit was applied; the edit is applied and nothing recorded that question. | **structural** |
> | 2026-11-28 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d7e1bf9840e8 -> a3d931b50eb4. Reason: ci.yml: the concurrency group is per commit on a push to main (github.sha) and stays per ref otherwise, with a two-line comment saying why; on:, cancel-in-progress, permissions and every job are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` a3d931b50eb4 -> 15b503e22758. Reason: Read the diff of each pinned workflow; no step's behaviour changes. checks.yml: the test and acceptance steps pass matrix.shard to ci-tests.sh through env SHARD instead of an inline expression. ci.yml: the changeset job passes the base ref, pull request number and repository through env instead of inline expressions, and the release-invariants checkout sets persist-credentials: false. publish-release.yml: matrix.target reaches the install, build and package steps through env TARGET, and the build and upload jobs gain timeout-minutes 20 and 5. All for platform workflow-lint R4. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 15b503e22758 -> 8d213fec3d19. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 8d213fec3d19 -> 4ef37910a5fc. Reason: ci.yml adds the authority-base job (builds the base branch's urzua and judges diff.decider-required and the record-reading rules with the base config) and makes ci need it, allowing it to skip only on push; the existing jobs, triggers, concurrency and changeset gate this record cites are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 4ef37910a5fc -> 675acc9288ee. Reason: ci.yml (platform v0.11.0, 736dd7eb): the workflow-level concurrency group becomes a per-job group (workflow, job, matrix index, pull request number or commit) still cancelled only by a pull-request synchronize; a changes job (platform changes unit, full history, plus a step that forces the full lane for any path outside rust/crates/<package>/) feeds checks.yml's mode and packages and is a need of ci; changeset and workflow-lint use the v0.11.0 units; the triggers (opened, synchronize, reopened, labeled, unlabeled, merge_group, push to main, no workflow_dispatch), the changeset gate's live label read, authority-base and the ci aggregate's allow-skipped are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 675acc9288ee -> 98390948ea89. Reason: ci.yml: each job-level concurrency group names its job literally instead of github.job, which is empty in a job-level group and put every job of a run in one group so they cancelled each other, with the header comment saying so; triggers, jobs, the changeset gate and the ci aggregate are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | The fix is realized another way: `ci.yml` drops `labeled`/`unlabeled` (RFC-1 R2) and moves to per-job concurrency groups whose `cancel-in-progress` is true for any `pull_request` event, so a label starts no run and cannot cancel one, and a push to `main` or a merge-queue run is never cancelled. A `reopened` event on an unchanged commit while a run is in progress would still cancel it; that is not the case this record found. `Status` stays `Fixed`. **Why:** PR #800, platform `v0.11.0`'s workflow lint requires these types and this cancel expression. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 98390948ea89 -> 31e4ea715791. Reason: ci.yml: the pull_request types return to opened, synchronize, reopened and every job's cancel-in-progress to github.event_name == 'pull_request', both required by platform v0.11.0's workflow lint (RFC-1 R2), with the header comment saying a later label takes effect on a re-run (BUG-15, BUG-34); no job, step or gate changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 31e4ea715791 -> 0a3b3814accd. Reason: ci.yml and checks.yml: every urzuahq/platform reference (changes, changeset, workflow-lint and ci-gate in ci.yml; rust.yml, install-knope and ci-gate in checks.yml) moves from v0.11.0 (736dd7eb) to v0.11.1 (9682b81b), whose only changes to these units are rust.yml's lint, build, shards and test jobs spelling their job in their concurrency groups instead of the empty github.job (so they no longer cancel each other) and workflow-lint's R2.no-github-job and spelled-out-job-id checks, which this repository's workflows pass; no input, output, job, step or gate in either file changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0a3b3814accd -> 0e38f4632eef. Reason: ci.yml gains a homebrew-formula job (checkout, then make homebrew-formula-test) and lists it in the ci job's needs; no other job changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0e38f4632eef -> f6abad180727. Reason: ci.yml: the authority-base job (the base branch build judging diff.decider-required) is removed and dropped from the ci job's needs and allow-skipped list; the decider gate is now its own required check in decider.yml **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0e38f4632eef -> e6ff7b6bd493. Reason: ci.yml gained the test-changed-script job (runs scripts/test-changed-test.sh) and its entry in the ci job's needs list, and main's homebrew-formula job landed; the pinned gate and concurrency logic is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-22 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `.github/workflows/ci.yml` (Realized-by) e6ff7b6bd493 and f6abad180727 -> ba50a67ea0be; the new hash is the merged file's, which is the pinned file as merged by hand in the working tree, because git could not merge the two re-pinned commits of it automatically. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` ba50a67ea0be -> 949b97b74ac3. Reason: ci.yml: the gate (pinned release) job passes as-of 2026-11-20 and its comment says why; no other job, trigger or step changed (BUG-326). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 949b97b74ac3 -> a023f610d538. Reason: checks.yml, ci.yml and full.yml: only the platform SHA moved, v0.11.1 (agent-cli-contract v0.11.2) to v0.11.8; no job, trigger, step or input changed. The final gate is stricter by one case, a pull request into a branch other than the default one. What this record claims of the file still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
