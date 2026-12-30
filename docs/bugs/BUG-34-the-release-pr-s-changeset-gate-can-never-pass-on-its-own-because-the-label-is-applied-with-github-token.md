---
Stable-Id: 01M2MMFYSSGJWJ5X97Z0FQ5YHT
Status: Fixed
Found-in: 'shipping v0.2.1 -- the release PR''s approved `ci` run failed the changeset gate despite the PR carrying the `no-changeset` label, and only passed after a human removed and re-added the label by hand'
Realized-by: code:.github/workflows/ci.yml@sha256:a023f610d5389bf006b9223becef574c5b13f6f6907ddf1c92f0ff8cb90aea02
---
# 34 — The release PR's changeset gate can never pass on its own, because the label is applied with GITHUB_TOKEN

## What was wrong

`ci.yml`'s changeset job decides whether to run from the **event payload**:

```yaml
if: >-
  github.event_name == 'pull_request' &&
  !contains(github.event.pull_request.labels.*.name, 'no-changeset')
```

`knope.toml` opens the release PR and then labels it, in that order — `CreatePullRequest` has no
labels field, so the label is a separate `gh pr edit release --add-label no-changeset` step. The
`opened` event therefore carries a payload with no labels, and the job runs when it should skip. It
then fails, correctly by its own logic: the release PR consumes fragments and adds none.

`BUG-15` already fixed this class, by adding `labeled`/`unlabeled` to the trigger types so that
applying a label fires a fresh run with an updated payload. `SPEC-20` records it as *"always the case
for `prepare-release.yml`'s own automated PR"*.

**That fix is inert here.** knope applies the label using `GITHUB_TOKEN`, and GitHub does not trigger
workflows from `GITHUB_TOKEN` events. The corrective run `BUG-15` depends on never fires.

Re-running does not help either: GitHub replays a run with its original event payload, so a re-run
of the `opened` run sees no label again.

Observed while shipping `v0.2.1`. The gate only passed after a human removed and re-added the label,
which fired a genuine `labeled` event — and that run needed **no approval at all**, since the event
came from a real user.

## Why nothing caught it

`v0.2.0` was the flow's first end-to-end run and it was consumed by `BUG-27` and `BUG-28`; this gate
was never reached in a state where it could be observed. `BUG-15`'s own fix was verified by applying
a label as a human to a human-created PR, where it works correctly. Nothing exercised the one case
the fix names in its own record as the reason it exists.

This is the third symptom of one cause. `BUG-28`: a tag pushed with `GITHUB_TOKEN` triggers nothing,
silently. The release PR's own `ci`: created but held at `action_required`. This: a label applied
with `GITHUB_TOKEN` triggers nothing, so a fix that depends on that trigger does nothing.

## The fix

Stop reading the label from the event payload. The job now queries the PR's current labels at run
time:

```yaml
if: github.event_name == 'pull_request'     # job always starts
...
- name: check for the no-changeset opt-out
  run: gh pr view "$NUMBER" --json labels --jq '.labels[].name' | grep -qx 'no-changeset'
```

A payload snapshot can be stale; the PR's own state cannot be. This removes the staleness rather
than working around it, so it holds for a re-run too — a re-run replays the original payload, which
the job no longer consults.

`BUG-15`'s `labeled`/`unlabeled` trigger types stay, and remain load-bearing. The live read fixes a
*stale* payload — including on a re-run, which replays the original one — but not a label applied
*after* a run has started. That run correctly sees no label and fails, and only a `labeled` event
starts the correcting run.

Observed on `#43`: the `opened` run began at 09:11:02, the label landed at 09:12:29, and the
`labeled` run at 09:12:31 passed. The first failure was the gate working, not the defect recurring.
For the release PR specifically the ordering cannot bite, because the run is held at
`action_required` until a human approves it and knope's labelling step has long since finished.

Two consequences worth naming:

- The job now **runs and passes** where it previously **skipped**. That is the better shape under
  `ADR-29`'s "never a silent skip" rule: the log states that the opt-out was found, instead of the
  check simply not appearing.
- It needs `pull-requests: read`, declared at the job rather than widening the workflow default.

**The approval gate is not fixed by this** and is a separate cause: a `GITHUB_TOKEN`-created PR still
has its run held at `action_required`. That is one remaining manual step per release, addressed by
`RFC-30`. Before this fix it was two, and the second was undiscoverable — the failing job asked for
a label that was already present.

## References

- BUG-15 -- the fix this defeats; its `labeled`/`unlabeled` trigger types are correct and unreachable
  for this PR.
- BUG-28 -- the same cause, silent rather than noisy.
- RFC-30 -- the proposed fix: an App token, whose events do trigger workflows.
- ADR-45, SPEC-20 -- the flow and its spec; `SPEC-20` claims `BUG-15` covers this case.

## Regression test

the gate no longer reads the event payload at all, so staleness is unrepresentable rather than tested around -- the observable assertion is a release PR reaching green `ci` with no label handling, checkable on the next release

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-16 | Filed and fixed in the same change. **Why:** the workaround that unblocked `v0.2.1` -- removing and re-adding the label by hand -- is not something a release should require, and reading live state instead of a snapshot removes the failure mode rather than routing around it. The held-run approval is a different cause and stays open under `RFC-30`. | **substantive** |
> | 2026-09-16 | Initial record, `Status: Open`. **Why:** found by running the release rather than reading the workflow -- `BUG-15`'s fix reads as complete in both the record and `SPEC-20`, and is inert in exactly the case both cite as its motivation. | **structural** |
> | 2026-11-05 | `Regression-test` retired (ADR-84); it named no test, so `Realized-by` is unchanged and the original text is kept under Regression test. **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: .github/workflows/ci.yml@sha256:3d22f5501990 Reason: Pinned the files as they are now after checking each against the record it evidences: publish-release.yml still builds and uploads the archives itself (BUG-28), new_record.rs still renders only the configured YAML header and new_integration.rs still holds the test that a blockquote template does not override it (BUG-3), waiver.rs is_active still parses Expires as a date (BUG-31), prepare-release.yml still hands knope's nothing-to-release exit to release-guard.sh instead of failing (BUG-33), ci.yml's changeset job still reads the label live (BUG-34), knope.toml still releases from changesets only (BUG-35), main.rs and check_integration.rs still emit doctor as JSON (BUG-4), release-guard.test.sh still plants an unmatched-package fragment and asserts a nonzero exit (BUG-48), field_state.rs still carries the retired placeholder tokens (BUG-5), and generate-rule-table.py and the Makefile rule-table-check target still compare SPEC-2's rule table with the shipped rule set (BUG-52). BUG-29 and BUG-30 are not in this batch because the filename.title-consistency code they cite moved out of rules.rs. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 3d22f5501990 -> a2b830397530. Reason: Read the diff of each pinned file since the pin taken earlier in this branch (the changes main landed in ADR-98's sharded CI and the milestone Kind amendment) and the claim still holds. ci.yml: the required-check job now passes the toJSON of every needed job to .github/scripts/ci-gate.sh (a failure, a cancellation and a skip all fail it, only changeset may skip on a pull request) where it counted failures and cancellations inline, and the jobs and triggers the record names are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` a2b830397530 -> b738f035984a. Reason: ci.yml: the gate (pinned release) job's ref, version and sha256 moved from v0.3.0 to v0.4.2 (checksum of the v0.4.2 Linux archive); no other line changed, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` b738f035984a -> d6fdad2c5ec6. Reason: the pinned release moves from v0.4.2 to v0.4.4 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, and the version named in the action's examples); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d6fdad2c5ec6 -> fe22a1814fb9. Reason: ci.yml gains the install-script job, which runs scripts/install-test.sh, and the ci job now requires it; the jobs this record relies on are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` fe22a1814fb9 -> 4ea9e5c7cf7d. Reason: the pinned release moves from v0.4.4 to v0.4.5 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, the version named in the action's examples, the README's gate example); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 4ea9e5c7cf7d -> 0912db414050. Reason: the pinned release moves from v0.4.5 to v0.4.6 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, the version named in the action's examples, the README's gate example); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0912db414050 -> d967686a9762. Reason: ci.yml: the pinned-release gate job's ref, version and linux archive sha256 move from v0.4.6 to v0.4.7; nothing else changed. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d967686a9762 -> d7e1bf9840e8. Reason: ci.yml: the pull_request types drop edited, workflow_dispatch is removed, and cancel-in-progress is true only for a pull_request synchronize event, with comments updated; no job, step or gate script changed, so the claim about the jobs this record cites still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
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
