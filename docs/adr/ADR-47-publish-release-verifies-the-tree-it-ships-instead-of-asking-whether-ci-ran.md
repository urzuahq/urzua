---
Stable-Id: 01M2MP1F6VY4TNSH7J1QFMES1R
Status: Accepted
Embodiment: Implemented
Realized-by: code:.github/workflows/checks.yml@sha256:3bae80e7eea0adc3b35dfc28bf529c5b77c8da6957e1a2b7639142c83f789b6c, code:.github/workflows/ci.yml@sha256:ba50a67ea0be5fb069dd7926f627fee7a45020623d89dce709f46d1f5433a256, code:.github/workflows/publish-release.yml@sha256:8d8decd29082e092290baab90178eced6eddb80457d2dab5a59a01cff037247c
Date: 2026-09-16
Accepted-on: 2026-09-16
Author: beauwilliams
Deciders: beauwilliams
Supersedes / Superseded-by: —
Derives-from: ADR-45
---
# 47 — publish-release verifies the tree it ships, instead of asking whether ci ran

## Context

`ADR-45`'s amendment gave `publish-release.yml` a `verify-ci` job that queried the GitHub API for
the `ci` check-run's conclusion on the release PR's head sha, and refused to publish unless it read
`success`.

That gate cannot do what its name says. The release PR is opened by knope using `GITHUB_TOKEN`, and
GitHub holds workflow runs from such a PR at `action_required` until a human approves them. Until
someone clicks approve, the query returns `missing` — verified directly while shipping `v0.2.1`, on
commit `1abe6aa`. So `verify-ci` does not answer "did this tree pass"; it answers "did a human
approve a run." Merging before that approval publishes nothing and leaves `main` carrying a version
bump with no tag.

Two further facts make the original justification unsound. `ADR-45`'s amendment claimed the head sha
"definitively finished (it gated the merge)" — `main` has no branch protection, so nothing gates any
merge, and `#39` was `MERGEABLE` with `ci` never having run. And the head sha is not the released
tree: the tag lands on the squash commit created on `main` (`44939ca` for `v0.2.1`), a different
commit from the PR head (`1abe6aa`) and from the default checkout ref for the triggering event.

`RFC-30` proposed the other direction: act as a GitHub App so those events trigger workflows
normally. It would have worked.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| Keep `verify-ci` as-is | No change | Gate is unsatisfiable without a human click; verifies a commit that is not the one being released |
| **Run the checks in `publish-release.yml`** | No cross-workflow dependency to be absent; verifies the exact released commit; no new identity or secret | Adds the check runtime to every publish; needs the job definition shared to avoid drift |
| A GitHub App token (`RFC-30`) | Removes the approval; events behave normally | A new external identity, a private key to hold and rotate, and it still only *infers* the released tree from the PR head |
| A classic PAT | Same trigger behaviour | Long-lived, person-tied, broader scope than this repo |

## Decision

In the context of a publish gate that could only ever report whether a human clicked approve, and
which checked a commit that is not the one being tagged, we decided: **`publish-release.yml` runs
the checks itself, against the exact commit it is about to release.**

- The build/test/self-host gate moves into `checks.yml`, a `workflow_call` reusable workflow.
  `ci.yml` and `publish-release.yml` both call it, so there is one definition rather than two that
  can drift.
- `publish-release.yml`'s `verify` job passes
  `ref: ${{ github.event.pull_request.merge_commit_sha }}` — for a squash merge, the commit
  created on `main`, which is the commit knope tags. Naming it beats inferring it.
- `verify-ci`'s API query is deleted, along with its `checks: read` permission.

This is the same move `BUG-28` made: a cross-workflow dependency that structurally could not fire was
removed rather than worked around.

**`RFC-30` is rejected.** Its three motivations are now covered without a new identity: the tag
trigger by `BUG-28` (and deliberately not depended on again — see Consequences), the stale label
payload by `BUG-34`, and the held `ci` run by this decision. `AGENTS.md`'s rule against speculative
capability applies to an App that would exist only to restore a trigger nothing needs.

## Reversibility

Cheap. Restore the `verify-ci` job from git history and delete `checks.yml`, inlining its job back
into `ci.yml`. No data format changes, no external state. Adopting `RFC-30` later remains open if a
future need — a required status check on `main`, say — makes the approval genuinely blocking rather
than merely tedious.

## Consequences

- **One manual step per release instead of two**, and the remaining one — merging the release PR — is
  the deliberate act `ADR-45` exists to create, not a defect.
- **The release PR's own `ci` run stays held** at `action_required` and the PR shows `UNSTABLE`. That
  is now cosmetic: nothing consumes its conclusion. Approving it remains available as an early
  signal. `ci` is deliberately **not** filtered off the release branch — `SPEC-20` already records
  why a filtered required check can deadlock a merge, and that trap stays shut.
- **The checks now run twice for a release** (once on the PR if approved, once here). Accepted: the
  second run is the one that verifies the released commit, and the cache makes it cheap.
- **`checks.yml` is called, never triggered.** It has no `on:` trigger other than `workflow_call`, so
  it cannot run on its own and has no independent check-run to mistake for a gate.
- **The check-run name changes** from `rust (fmt, clippy, test, build)` to a caller-prefixed form,
  because that is how reusable workflows report. Harmless today — `main` has no required checks — but
  it must be accounted for if branch protection is ever added.
- **This decision does not restore the tag-triggered build.** `BUG-28`'s fix stands on its own.
  Were a future token choice to make tag pushes trigger workflows again, splitting build/upload back
  out would re-couple binaries to a token decision, which is how `v0.2.0` shipped empty.

## References

- ADR-45 -- the two-step release flow; this replaces the `verify-ci` job its amendment introduced.
- BUG-28 -- the same move, one layer down: delete the dependency rather than work around it.
- BUG-34 -- the stale label payload, fixed alongside this.
- BUG-33 -- unrelated and still open; `prepare-release` going red on a `no-changeset` merge is
  knope's behaviour, not a trigger question.
- RFC-30 -- rejected here; the reasoning is kept because "why not just an App token" is the obvious
  question to ask later.
- SPEC-20 -- the CI/CD reference this changes.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-16 | Initial decision. **Why:** shipping `v0.2.1` showed `verify-ci` could only ever report whether a human clicked approve, and that it checked a commit other than the one being tagged. Both were invisible until the flow ran end to end without a defect consuming the run. | **structural** |
> | 2026-11-04 | Tool-authored (by beauwilliams): recomputed `Embodiment` from `Realized-by: code:.github/workflows/checks.yml, code:.github/workflows/ci.yml, code:.github/workflows/publish-release.yml` -- stated `Implemented` disagreed with the computed value. | **structural** |
> | 2026-11-04 | Backfilled `Accepted-on` from git history, commit 43982d054. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: .github/workflows/checks.yml@sha256:4afa5fe0db59, .github/workflows/ci.yml@sha256:3d22f5501990, .github/workflows/publish-release.yml@sha256:530bdeeececf Reason: Pinned the files as they are now after checking each against the record it evidences: header.rs still parses the declared YAML frontmatter shape (ADR-17), fix.rs still has detect_repairs (ADR-19), urzua-id still builds ULID stable ids (ADR-21), main.rs still prints JSON with no --format flag on check (ADR-23), urzua-io still resolves the attesting identity in the ADR-31 order, scripts/generate-dashboard.py still generates the static dashboard (ADR-37), report.rs still defines Report and Notice and main.rs still emits them (ADR-46), publish-release.yml still verifies the tree it ships through checks.yml (ADR-47), knope.toml still releases from changesets (ADR-48), and ci.yml still gates changesets on .github/release-paths (ADR-49). **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Embodiment` from `Realized-by: code:.github/workflows/checks.yml@sha256:4afa5fe0db59c78f2954f105354af9f42c4fef044c7a0e960384c59aa880313d, code:.github/workflows/ci.yml@sha256:3d22f5501990754b5b20fd4a05ebb02b6ed70013382eb19a4f838ffd49610036, code:.github/workflows/publish-release.yml@sha256:530bdeeececf77737d4d162e8aba4c8685bcc73834140675ed8565e3a04aef25` -- stated `Drift detected` disagreed with the computed value `Implemented`. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 4afa5fe0db59 -> 3bd0a6795184, `.github/workflows/ci.yml` 3d22f5501990 -> a2b830397530. Reason: Read the diff of each pinned file since the pin taken earlier in this branch (the changes main landed in ADR-98's sharded CI and the milestone Kind amendment) and the claim still holds. checks.yml: the single rust job became parallel lint, build, three nextest test shards, four acceptance shards, an acceptance-gate and a result job (ADR-98), and every step the record relies on (fmt, clippy, deny, the records gate, the release guards, the rule table check, the gate action tests and harness status) is still run; ci.yml: the required-check job now passes the toJSON of every needed job to .github/scripts/ci-gate.sh (a failure, a cancellation and a skip all fail it, only changeset may skip on a pull request) where it counted failures and cancellations inline, and the jobs and triggers the record names are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 3bd0a6795184 -> a201f4e57f5f. Reason: checks.yml: the only change since the pinned version is the four tool-download curl lines (cargo-deny, cargo-machete), which gained --retry 5 --retry-all-errors --retry-delay 5 and changed -sSLfo to -sSLf with a separate -o (#441); no step, job or check changed, so the evidence still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` a201f4e57f5f -> ad6ab57882df. Reason: checks.yml gained one additive, report-only step in the build job (no stale evidence pins: runs fix --rebaseline without --apply and fails unless the report status is ok); no existing step changed, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` ad6ab57882df -> 0a3547c3f12a. Reason: Read the diff of checks.yml since the pin: the only change is one env entry on the test job, URZUA_BUG_LISTS_MAY_GROW, set from the bug-lists-grow pull request label for acceptance_bug_gate.rs; no step, job, trigger or ordering changed, so the claim about the workflow still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 530bdeeececf -> 0a1fc6e498fb. Reason: the macOS build runner image changed from macos-14, which GitHub retired, to macos-latest, with MACOSX_DEPLOYMENT_TARGET 11.0 set for the macOS build; the Intel Mac build was dropped so a release carries two archives; install.sh now fails clearly on an Intel Mac; nothing else changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` a2b830397530 -> b738f035984a. Reason: ci.yml: the gate (pinned release) job's ref, version and sha256 moved from v0.3.0 to v0.4.2 (checksum of the v0.4.2 Linux archive); no other line changed, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 0a3547c3f12a -> e166badec9b1. Reason: checks.yml: the stale-pin step's suggested re-pin command now includes --actor (agent or human), required under a gh-verified identity; the rest of the workflow this record cites is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` b738f035984a -> d6fdad2c5ec6. Reason: the pinned release moves from v0.4.2 to v0.4.4 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, and the version named in the action's examples); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d6fdad2c5ec6 -> fe22a1814fb9. Reason: ci.yml gains the install-script job, which runs scripts/install-test.sh, and the ci job now requires it; the jobs this record relies on are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` fe22a1814fb9 -> 4ea9e5c7cf7d. Reason: the pinned release moves from v0.4.4 to v0.4.5 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, the version named in the action's examples, the README's gate example); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 4ea9e5c7cf7d -> 0912db414050. Reason: the pinned release moves from v0.4.5 to v0.4.6 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, the version named in the action's examples, the README's gate example); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0912db414050 -> d967686a9762. Reason: ci.yml: the pinned-release gate job's ref, version and linux archive sha256 move from v0.4.6 to v0.4.7; nothing else changed. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d967686a9762 -> d7e1bf9840e8. Reason: ci.yml: the pull_request types drop edited, workflow_dispatch is removed, and cancel-in-progress is true only for a pull_request synchronize event, with comments updated; no job, step or gate script changed, so the claim about the jobs this record cites still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-28 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d7e1bf9840e8 -> a3d931b50eb4. Reason: ci.yml: the concurrency group is per commit on a push to main (github.sha) and stays per ref otherwise, with a two-line comment saying why; on:, cancel-in-progress, permissions and every job are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` e166badec9b1 -> de9860167c3a, `.github/workflows/ci.yml` a3d931b50eb4 -> 15b503e22758, `.github/workflows/publish-release.yml` 0a1fc6e498fb -> 5e64e08cc31c. Reason: Read the diff of each pinned workflow; no step's behaviour changes. checks.yml: the test and acceptance steps pass matrix.shard to ci-tests.sh through env SHARD instead of an inline expression. ci.yml: the changeset job passes the base ref, pull request number and repository through env instead of inline expressions, and the release-invariants checkout sets persist-credentials: false. publish-release.yml: matrix.target reaches the install, build and package steps through env TARGET, and the build and upload jobs gain timeout-minutes 20 and 5. All for platform workflow-lint R4. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` de9860167c3a -> d4fcd668bc26, `.github/workflows/ci.yml` 15b503e22758 -> 8d213fec3d19, `.github/workflows/publish-release.yml` 5e64e08cc31c -> 65c8a4f2489d. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` d4fcd668bc26 -> e39e4ba33053. Reason: Read the diff of each pinned file: checks.yml's test job caches and installs everystate 0.4.5 (cargo install --locked, actions/cache v6.1.0 pinned by sha) after the nextest install, for MILE-382's lifecycle model tests; no existing step, gate or tool version changes. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` e39e4ba33053 -> 661d3e662868. Reason: checks.yml gains one step, the informational check --stdin-path benchmark (MILE-398, decision 1060, continue-on-error); no existing step changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 661d3e662868 -> 409e401e9501. Reason: checks.yml (#750, the maintainer's Apply): the lint and test jobs are replaced by a rust job calling platform's reusable rust.yml at v0.9.0 (206fff26), which runs the same cargo fmt --check, clippy -D warnings, machete and deny, and the same three nextest shards (every target but acceptance) plus doctests under its leak guard with prefix urzua-, with fetch-depth 0, everystate 0.4.5 and the bug-lists-grow env as inputs; the knope, release-guard, release-invariants and leak-guard planted-violation steps move to a scripts job; the build, records gate, acceptance, acceptance-gate and result jobs are unchanged except that result needs rust and scripts. Every gate the record cites still runs on the pull request **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 8d213fec3d19 -> 4ef37910a5fc. Reason: ci.yml adds the authority-base job (builds the base branch's urzua and judges diff.decider-required and the record-reading rules with the base config) and makes ci need it, allowing it to skip only on push; the existing jobs, triggers, concurrency and changeset gate this record cites are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 65c8a4f2489d -> 4fae5fc9402e. Reason: publish-release.yml: the x86_64 Linux build runs in a rust:1.87.0-bullseye container pinned by digest (glibc 2.31) and a guard step fails the job when the binary needs a glibc newer than 2.31 or no versioned symbol is found; install.sh: the stated glibc minimum is 2.31; nothing else in either file changed (BUG-259) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 4fae5fc9402e -> 8d8decd29082. Reason: release identity fix (task 3114): prepare-release.yml commits as github-actions[bot] in the secret-free job and re-authors as the App's linked <slug>[bot] identity in the token job, checking tree, parent, message and branch are unchanged; publish-release.yml drops its unused local git identity step (knope tags through the API); release-invariants.sh/.test.sh add the check and cases that every workflow git identity is linked to an account. The behaviour each record pins (when a release PR is prepared, what publish verifies and uploads, the version/changeset invariants) is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 409e401e9501 -> 5346fe7fe610, `.github/workflows/ci.yml` 4ef37910a5fc -> 675acc9288ee. Reason: checks.yml (platform v0.11.0, 736dd7eb): rust.yml, install-knope and ci-gate move from v0.9.0/v0.6.0 to v0.11.0; the workflow takes mode, packages and os inputs passed to rust.yml (fast runs the touched packages' tests on ubuntu as one shard, full is the default and unchanged); the scripts, build, acceptance and acceptance-coverage jobs gain a per-job concurrency group cancelled only by a new pull-request commit; every step, the records gate, the acceptance shards and the result aggregate are otherwise unchanged and run in both lanes; ci.yml (platform v0.11.0, 736dd7eb): the workflow-level concurrency group becomes a per-job group (workflow, job, matrix index, pull request number or commit) still cancelled only by a pull-request synchronize; a changes job (platform changes unit, full history, plus a step that forces the full lane for any path outside rust/crates/<package>/) feeds checks.yml's mode and packages and is a need of ci; changeset and workflow-lint use the v0.11.0 units; the triggers (opened, synchronize, reopened, labeled, unlabeled, merge_group, push to main, no workflow_dispatch), the changeset gate's live label read, authority-base and the ci aggregate's allow-skipped are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 5346fe7fe610 -> cbff6b3f0854, `.github/workflows/ci.yml` 675acc9288ee -> 98390948ea89. Reason: checks.yml: each job-level concurrency group names its job literally (checks-scripts, checks-build, checks-acceptance, checks-acceptance-gate) instead of github.job, which is empty in a job-level group and put every job of a run in one group so they cancelled each other; no step, input or gate changed; ci.yml: each job-level concurrency group names its job literally instead of github.job, which is empty in a job-level group and put every job of a run in one group so they cancelled each other, with the header comment saying so; triggers, jobs, the changeset gate and the ci aggregate are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` cbff6b3f0854 -> 4588537c32c1, `.github/workflows/ci.yml` 98390948ea89 -> 31e4ea715791. Reason: checks.yml: cancel-in-progress of the scripts, build, acceptance and acceptance-gate groups returns to github.event_name == 'pull_request' (RFC-1 R2's workflow lint refuses any other expression); no step, input or gate changed; ci.yml: the pull_request types return to opened, synchronize, reopened and every job's cancel-in-progress to github.event_name == 'pull_request', both required by platform v0.11.0's workflow lint (RFC-1 R2), with the header comment saying a later label takes effect on a re-run (BUG-15, BUG-34); no job, step or gate changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 4588537c32c1 -> b6c9c0deaaad, `.github/workflows/ci.yml` 31e4ea715791 -> 0a3b3814accd. Reason: ci.yml and checks.yml: every urzuahq/platform reference (changes, changeset, workflow-lint and ci-gate in ci.yml; rust.yml, install-knope and ci-gate in checks.yml) moves from v0.11.0 (736dd7eb) to v0.11.1 (9682b81b), whose only changes to these units are rust.yml's lint, build, shards and test jobs spelling their job in their concurrency groups instead of the empty github.job (so they no longer cancel each other) and workflow-lint's R2.no-github-job and spelled-out-job-id checks, which this repository's workflows pass; no input, output, job, step or gate in either file changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0a3b3814accd -> 0e38f4632eef. Reason: ci.yml gains a homebrew-formula job (checkout, then make homebrew-formula-test) and lists it in the ci job's needs; no other job changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` b6c9c0deaaad -> 67df7e015296, `.github/workflows/ci.yml` 0e38f4632eef -> f6abad180727. Reason: checks.yml: the records gate's urzua-gate step no longer passes actors: true and sets skip-rules: diff.decider-required, so decider.yml judges that rule; ci.yml: the authority-base job is removed from the workflow, the ci job's needs and allow-skipped list; decider.yml carries the decider gate | **evidence** |
> | 2026-12-16 | The re-pin row above names two files and was written by hand from two tool rows, which dropped the agent attestation's closing sentence: **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0e38f4632eef -> e6ff7b6bd493. Reason: ci.yml gained the test-changed-script job (runs scripts/test-changed-test.sh) and its entry in the ci job's needs list, and main's homebrew-formula job landed; the pinned gate and concurrency logic is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-22 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `.github/workflows/ci.yml` (Realized-by) e6ff7b6bd493 and f6abad180727 -> ba50a67ea0be; the new hash is the merged file's, which is the pinned file as merged by hand in the working tree, because git could not merge the two re-pinned commits of it automatically. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-22 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 67df7e015296 -> 28bae836044b. Reason: checks.yml's build job gains one step after urzua harness status, which runs the agent CLI contract conformance action over the release binary the job already builds; no other step, job, trigger or permission changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-22 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 28bae836044b -> 3bae80e7eea0. Reason: checks.yml's contract conformance step no longer passes allow-prerelease, and the Makefile's conform target fetches the vendored commit itself and joins make ci, which docs/reference/ci.md now says; VERSION names v1.3.0 on the same commit as before; one contract test also checks next_action_argv **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |

## Amendment (2026-09-16): two Consequences corrected by the first real release

`v0.3.0` was the first release published under this decision, and it worked — `verify` ran the full
gate against `merge_commit_sha`, `release`/`build`/`upload` followed, three attested archives in two
minutes, no manual step. Two of the Consequences above describe it wrongly.

**"The release PR's own `ci` run stays held at `action_required`."** It does not run, correctly — but
it reports as **`failure` with zero jobs**, not as a pending hold. The distinction matters because a
red ✗ reads as "something broke" where a pending ⏸ reads as "waiting on you." It was mistaken for a
real failure within minutes of the release, by exactly the question the shape invites: *there was a
failure in the CI and it still got released.* Nothing was wrong — but the check's appearance argues
otherwise on every release, which is `BUG-33`'s "a gate nobody reads" arriving by another route.

**"The checks now run twice for a release (once on the PR if approved, once here)."** They ran
**once**. The "if approved" condition does not hold by default and, after this decision, there is no
reason for anyone to approve it. The doubled runtime this Consequence accepted as a cost is not being
paid.

`RFC-30` is reopened as `Draft` on the strength of the first point: an App-token-created PR would
execute its run and pass, which is the only mitigation that makes the check honest rather than merely
explained. Filtering it away is impossible (`pull_request.branches:` filters the base branch, and a
job-level `if:` never evaluates because the hold precedes job selection), and a synthetic passing
check would assert a verification that did not occur.

The decision itself is unchanged and is working. Only its description of the aftermath was wrong.
> | 2026-11-04 | `Embodiment` recomputed by `urzua fix`: `Drift detected`. **Why:** every file named in `Realized-by` has changed since this line was last verified, and this pass did not re-verify it, so the record states the drift instead of a stale `Implemented`; the Decision is unchanged. | **substantive** |
