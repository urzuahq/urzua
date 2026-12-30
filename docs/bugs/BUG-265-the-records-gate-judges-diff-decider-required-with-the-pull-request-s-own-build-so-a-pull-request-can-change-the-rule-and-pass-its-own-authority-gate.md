---
Stable-Id: 01M9AZH28500BPNCMA2DPQSEJH
Status: Fixed
Found-in: "A review of the records gate in .github/workflows/checks.yml on main at 357ec5e1, 2026-12-08"
Realized-by: code:.github/workflows/decider.yml@sha256:c60f2460cb54fbf206c151a46fcb2e8447835988385aa922e83545a40e1591ff, code:.github/scripts/base-authority-gate.sh@sha256:0158097b2958d1f719d924b2b9e61c96717e9a69b9545bd29e782e7d7615f409, test:.github/scripts/base-authority-gate.test.sh@sha256:8c2d6c776450b6a3d928e642543e3598fd3e08a49e05ecb1713c39ea8f6b4931
Implements:
---
# 265 — The records gate judges diff.decider-required with the pull request's own build, so a pull request can change the rule and pass its own authority gate

## What was wrong

The `build` job in `.github/workflows/checks.yml` builds urzua from the pull request and runs the
records gate (`.github/actions/urzua-gate`, `binary: rust/target/release/urzua`) with that build.
`diff.decider-required` is the check that a gated status move or a protected-path change was made
or approved by a decider (`ADR-89` section 4). Its code (`rust/crates/urzua-core/src/rules/decider.rs`,
`authority.rs`, the actors handling in `urzua-cli`) lives under `rust/`, which is not a protected
path. A pull request could therefore change that code so the rule reports nothing, and in the same
pull request change a protected path or move a record to a gated status. The gate would judge it
with the changed rule and pass.

Reproduced on a disposable worktree of main at 357ec5e1: `decider_required` changed to drop every
finding, `.github/workflows/ci.yml` given one extra line, and the ADR at `Proposed` moved to
`Accepted`, with an actors file naming a non-decider author. The pull request's build reported 0
`diff.decider-required` findings and exited 0; the build of main reported the protected-path change
and the gated move as errors and exited 1.

The `gate-released` job does not cover this: it runs the pinned v0.4.7 release over that release's
own corpus, not over the pull request's diff.

## Why nothing caught it

The gate was designed to self-host: urzua's own CI judges its records with the binary it just
built, which is right for every rule except the one that decides who may change the gate. The
decider table is read from the base revision (`authority.decider_table: base`) and the head's
rule settings cannot loosen the base's, but both protections are code in the build being judged.
Nothing ran the rule from a build the pull request could not change.

## References

- The fix is a CI change under `.github/`, a protected path, so it arrives as a patch the
  maintainer applies: a job, first `authority-base` in `ci.yml` and since 2026-12-22 the `decider gate`
  of `.github/workflows/decider.yml`, a required check of its own, that on a pull request
  and in a merge queue builds urzua from the base branch, loads the base branch's
  `.urzua/config.yaml`, and runs `check --base origin/<base> --rules diff.decider-required
  --actors FILE` on the head checkout. The verdict script (`.github/scripts/base-authority-gate.sh`)
  is taken from the base branch, fails when a selected rule did not run or the check could not run,
  and blocks on an unwaived non-info `diff.decider-required` finding.
- `diff.decider-required` judges only a record it can read. A pull request can leave a gated record
  unreadable to the base build and so never examined: a symlink to a file holding `Status:
  Accepted` (`identity.record-symlink-escapes`), the frontmatter fences removed, or `Status` written
  twice (`header.required-fields`); each exited 0 with 0 gated paths examined. The same run therefore
  also selects the rules that decide whether a record is read and what its status and identity are
  (`identity.record-symlink-escapes`, `identity.collision`, `header.required-fields`,
  `header.case-variant-key`, `header.field-case-mismatch`, `status.undeclared-value`,
  `filename.identity-pattern`) and blocks on their non-info findings on a path the pull request
  changes, or with no path. Their waivers are not honoured there: the pull request can add a waiver
  record, and one scoped to the record with the fences removed let it pass. Their findings
  elsewhere, and every other rule's, are the head build's gate's to judge.
- A head configuration the base build cannot parse is never loaded by that job; changing it is a
  protected-path change the job reports.
- What remains outside it is the accepted risk of `ADR-89` section 4: a pull request that changes
  its own workflow is run with that workflow.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Initial record, `Status: Open`. **Why:** the fix is a protected CI change the maintainer applies; the record stays `Open` until it is on main. | **structural** |
> | 2026-12-08 | References name the record-reading rules the base run also blocks on, without their waivers. **Why:** a review found a pull request could make a gated record unreadable to the base build (a symlink, the fences removed, `Status` written twice) so its status move was never examined, and a waiver the pull request adds silenced the rule that reports it. | **structural** |
> | 2026-12-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: .github/workflows/ci.yml@sha256:4ef37910a5fc, .github/scripts/base-authority-gate.sh@sha256:efaf0decd7a2, .github/scripts/base-authority-gate.test.sh@sha256:86a6825d0f18 Reason: the authority-base job in ci.yml runs base-authority-gate.sh, taken from the base branch, with the base branch's build and config; base-authority-gate.test.sh runs first in the job and plants the verdict cases (blocking, info and waived decider findings, read-rule findings on changed and unchanged paths, with no path and waived, a rule that did not run, a run that could not run, non-JSON output, a missing base ref) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-08 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 4ef37910a5fc -> 675acc9288ee. Reason: ci.yml (platform v0.11.0, 736dd7eb): the workflow-level concurrency group becomes a per-job group (workflow, job, matrix index, pull request number or commit) still cancelled only by a pull-request synchronize; a changes job (platform changes unit, full history, plus a step that forces the full lane for any path outside rust/crates/<package>/) feeds checks.yml's mode and packages and is a need of ci; changeset and workflow-lint use the v0.11.0 units; the triggers (opened, synchronize, reopened, labeled, unlabeled, merge_group, push to main, no workflow_dispatch), the changeset gate's live label read, authority-base and the ci aggregate's allow-skipped are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 675acc9288ee -> 98390948ea89. Reason: ci.yml: each job-level concurrency group names its job literally instead of github.job, which is empty in a job-level group and put every job of a run in one group so they cancelled each other, with the header comment saying so; triggers, jobs, the changeset gate and the ci aggregate are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 98390948ea89 -> 31e4ea715791. Reason: ci.yml: the pull_request types return to opened, synchronize, reopened and every job's cancel-in-progress to github.event_name == 'pull_request', both required by platform v0.11.0's workflow lint (RFC-1 R2), with the header comment saying a later label takes effect on a re-run (BUG-15, BUG-34); no job, step or gate changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 31e4ea715791 -> 0a3b3814accd. Reason: ci.yml and checks.yml: every urzuahq/platform reference (changes, changeset, workflow-lint and ci-gate in ci.yml; rust.yml, install-knope and ci-gate in checks.yml) moves from v0.11.0 (736dd7eb) to v0.11.1 (9682b81b), whose only changes to these units are rust.yml's lint, build, shards and test jobs spelling their job in their concurrency groups instead of the empty github.job (so they no longer cancel each other) and workflow-lint's R2.no-github-job and spelled-out-job-id checks, which this repository's workflows pass; no input, output, job, step or gate in either file changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0a3b3814accd -> 0e38f4632eef. Reason: ci.yml gains a homebrew-formula job (checkout, then make homebrew-formula-test) and lists it in the ci job's needs; no other job changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0e38f4632eef -> f6abad180727. Reason: ci.yml: the authority-base job (the base branch build judging diff.decider-required) is removed and dropped from the ci job's needs and allow-skipped list; the decider gate is now its own required check in decider.yml **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0e38f4632eef -> e6ff7b6bd493. Reason: ci.yml gained the test-changed-script job (runs scripts/test-changed-test.sh) and its entry in the ci job's needs list, and main's homebrew-formula job landed; the pinned gate and concurrency logic is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-22 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `.github/workflows/ci.yml` (Realized-by) e6ff7b6bd493 and f6abad180727 -> ba50a67ea0be; the new hash is the merged file's, which is the pinned file as merged by hand in the working tree, because git could not merge the two re-pinned commits of it automatically. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/scripts/base-authority-gate.sh` efaf0decd7a2 -> 57e12f714320, `.github/scripts/base-authority-gate.test.sh` 86a6825d0f18 -> 95c212fee414. Reason: base-authority-gate.sh compares the changed paths byte for byte in the shell instead of through jq, and fails when the report's findings are not a list it can read (BUG-313); which rules it judges, and by whose build and configuration, is unchanged; its test gains the cases **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/scripts/base-authority-gate.sh` 57e12f714320 -> c20c64df89bd, `.github/scripts/base-authority-gate.test.sh` 95c212fee414 -> 8c2d6c776450. Reason: base-authority-gate.sh names the base by its full ref in its three git and urzua calls, and its test expects that command line; what the gate judges and when it fails is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/scripts/base-authority-gate.sh` c20c64df89bd -> 0158097b2958. Reason: base-authority-gate.sh: one comment reworded; the script does the same **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` ba50a67ea0be -> 949b97b74ac3. Reason: ci.yml: the gate (pinned release) job passes as-of 2026-11-20 and its comment says why; no other job, trigger or step changed (BUG-326). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 949b97b74ac3 -> a023f610d538. Reason: checks.yml, ci.yml and full.yml: only the platform SHA moved, v0.11.1 (agent-cli-contract v0.11.2) to v0.11.8; no job, trigger, step or input changed. The final gate is stricter by one case, a pull request into a branch other than the default one. What this record claims of the file still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-30 | The fix's text names the job that judges today, `decider gate` in `decider.yml`, and the pin follows it. **Why:** the job moved on 2026-12-16 and the text and pin did not; found by reading finished records before release 0.5.5. | **structural** |
> | 2026-12-30 | Pin moved to another locator (attested by beauwilliams, identity: gh-verified, actor: agent): `code:.github/workflows/ci.yml`@sha256:a023f610d5389bf006b9223becef574c5b13f6f6907ddf1c92f0ff8cb90aea02 -> `code:.github/workflows/decider.yml`@sha256:c60f2460cb54fbf206c151a46fcb2e8447835988385aa922e83545a40e1591ff. Reason: the job that judges diff.decider-required with the base branch's build is decider gate in decider.yml since 2026-12-16; ci.yml no longer holds it **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-30 | The text says the `decider gate` job judges since 2026-12-22, not 2026-12-16; the two rows above this one give the earlier date. **Why:** `decider.yml` reached `main` on 2026-12-22 with pull request 887, as `git log --first-parent` of that file shows. | **structural** |
