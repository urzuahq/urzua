---
Stable-Id: 01M2MRXWKQW6E283350K1SJ0YQ
Status: Accepted
Embodiment: Implemented
Realized-by: code:.github/release-paths@sha256:a2e6ccc8a52efa7b2ba9e17151a0d6e8816a9529f67ee4ae2e78f362362685e3, code:.github/workflows/ci.yml@sha256:a023f610d5389bf006b9223becef574c5b13f6f6907ddf1c92f0ff8cb90aea02
Date: 2026-09-16
Accepted-on: 2026-09-16
Author: beauwilliams
Deciders: beauwilliams
Supersedes / Superseded-by: —
Derives-from: ADR-29
---
# 49 — The changeset gate applies only to PRs that touch what an installer receives

## Context

`ADR-29`'s gate asks every PR one question: does this change need a changelog entry? Answer with a
`.changeset/*.md` fragment, or with the `no-changeset` label. Neither, and CI fails. The point is that
"I forgot" must not be indistinguishable from "I decided it wasn't needed" — the same silent-failure
class as `BUG-27` and `BUG-28`.

The question is worth asking. It is not worth asking of every PR.

This repository tracks 225 files under `docs/`, 39 under `rust/`, plus `ts/`, `platform/` and
`scripts/`. `[package]` versions only `rust/Cargo.toml`, and the published archive contains the
built binary, `README.md` and `LICENSE`. A PR touching only `docs/` or `.github/` **cannot** affect
what an installer receives — the answer is determined by the repository's structure, not by a
judgement anyone needs to make.

Of the four PRs merged on 2026-09-16, three touched zero files under `rust/`. Each required a human
to apply a label asserting something already known, and each produced a spurious failed run while the
label caught up with the already-started job — the ordering case `BUG-34` documents.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| Keep asking every PR | Simple; one rule, no exceptions | Ceremony on the majority of PRs, and a spurious red run each time a label lands after the run starts |
| **Scope the gate to declared release-affecting paths** | The question is asked only where a human judgement exists; the label keeps its meaning instead of becoming reflex | A second declared list to keep true |
| Auto-apply the label from paths | No new concept | A label asserting "I decided" that nobody decided is worse than no label -- it launders a computation as a judgement |
| Drop the gate | No friction | Restores exactly the ambiguity `ADR-29` exists to remove |

## Decision

In the context of a repository where most PRs cannot affect the published artifact, we decided: **the
changeset gate applies only to PRs touching paths declared in `.github/release-paths`.** A PR touching
none of them passes with a log line saying why, and needs no label.

The declared set is `rust/`, `README.md`, `LICENSE`.

**The paths are declared in one file, not inlined in the workflow.** When the release surface changes,
there is one place to change. This is `ADR-44`'s move applied to CI: stop hardcoding a list that
something else already determines.

**Deliberately not the same list as `publish-release.yml`'s packaging step.** That step copies files
*into* the archive; this one names paths whose *change* can affect it. They overlap on `README.md` and
`LICENSE` and differ on `rust/`, which is source that produces the binary rather than a file that
ships. Deriving one from the other would be wrong because they are different questions.

**The third option deserves its rejection recorded.** Auto-applying `no-changeset` from paths would
remove the same friction, and it is worse: the label would then mean "a script computed this" on some
PRs and "a human decided this" on others, with nothing distinguishing them. A label that sometimes
records a judgement and sometimes records a computation records neither.

## Reversibility

Delete `.github/release-paths` and the `scope` step; the gate returns to asking every PR. No data
format changes.

## Consequences

- **The label keeps its meaning.** It is now applied only where a human judgement genuinely exists: a
  `rust/` change that is internal-only, like a refactor or a test. On those PRs it carries
  information rather than being reflex.
- **Most PRs lose a manual step** and the spurious failed run that came with it.
- **A second list must stay true.** Adding a file to the published archive without adding it here
  silently narrows the gate. No drift check is built: the archive's contents have changed once in
  this repo's history, so a checker would be speculative capability (`AGENTS.md`). If it drifts once,
  that is the evidence to build one.
- **`SPEC-20`'s "deliberately unfiltered" warning still holds and is not contradicted.** That warns
  against `paths:` filters on the *workflow trigger*, where a filtered required check can fail to
  report and deadlock a merge. This computes paths *inside* a job that always runs: the check always
  reports, it just decides differently.
- **A PR moving a file into `rust/` is caught**, since the gate reads the changed-path list rather
  than the current tree.

## References

- ADR-29 -- the gate this narrows; its purpose is unchanged.
- ADR-44 -- declaring a list once rather than hardcoding it in the code that consumes it.
- BUG-34 -- the ordering case that made this friction visible three times in one day.
- BUG-35, ADR-48 -- the adjacent question of what triggers a release, decided the same day.
- SPEC-20 -- the CI/CD reference; its trigger-filter warning is distinguished above.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-16 | Initial decision. **Why:** three of four PRs merged that day touched nothing an installer receives, and each still required a label asserting it -- a question the repository's own structure already answers. Recorded as a decision rather than a workflow tweak because it narrows what `ADR-29`'s gate means. | **structural** |
> | 2026-11-04 | `Embodiment` recomputed by `urzua fix`: `Drift detected`. **Why:** every file named in `Realized-by` has changed since this line was last verified, and this pass did not re-verify it, so the record states the drift instead of a stale `Implemented`; the Decision is unchanged. | **substantive** |
> | 2026-11-04 | Tool-authored (by beauwilliams): recomputed `Embodiment` from `Realized-by: code:.github/release-paths, code:.github/workflows/ci.yml` -- stated `Implemented` disagreed with the computed value. | **structural** |
> | 2026-11-04 | Backfilled `Accepted-on` from git history, commit 08222833f. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: .github/release-paths@sha256:a2e6ccc8a52e, .github/workflows/ci.yml@sha256:3d22f5501990 Reason: Pinned the files as they are now after checking each against the record it evidences: header.rs still parses the declared YAML frontmatter shape (ADR-17), fix.rs still has detect_repairs (ADR-19), urzua-id still builds ULID stable ids (ADR-21), main.rs still prints JSON with no --format flag on check (ADR-23), urzua-io still resolves the attesting identity in the ADR-31 order, scripts/generate-dashboard.py still generates the static dashboard (ADR-37), report.rs still defines Report and Notice and main.rs still emits them (ADR-46), publish-release.yml still verifies the tree it ships through checks.yml (ADR-47), knope.toml still releases from changesets (ADR-48), and ci.yml still gates changesets on .github/release-paths (ADR-49). **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Embodiment` from `Realized-by: code:.github/release-paths@sha256:a2e6ccc8a52efa7b2ba9e17151a0d6e8816a9529f67ee4ae2e78f362362685e3, code:.github/workflows/ci.yml@sha256:3d22f5501990754b5b20fd4a05ebb02b6ed70013382eb19a4f838ffd49610036` -- stated `Drift detected` disagreed with the computed value `Implemented`. | **structural** |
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
