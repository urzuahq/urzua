---
Stable-Id: 01M6R3NK4GWRMJ1PXFNHSKT27V
Status: Superseded
Embodiment: Implemented
Realized-by: code:.github/workflows/ci.yml@sha256:949b97b74ac364938d4f955721931209f3586fc03a6bacfc1259147028ffde1d
Date: 2026-09-06
Accepted-on: 2026-09-06
Author: beauwilliams
Deciders: beauwilliams
Supersedes / Superseded-by: ADR-29
Derives-from: —
---
# 28 — Changelog lockstep, verified in CI; never auto-generated

## Context

`CHANGELOG.md` has stated its own purpose since it was created: "Written for the person installing
it — what changed for you — not a commit dump." It has been stale since `v0.1.0` while real,
user-visible commands (`explain`, `graph`, `fix --apply`, `migrate ids`, `migrate schema --report`,
now `new`) shipped with nothing recorded about them. Nothing in CI checks that the file is kept
current, so staleness is silent until a release, at which point it's a scramble to reconstruct what
actually shipped since the last tag.

The two shapes considered: auto-generate changelog prose from commit messages or PR titles (several
public tools do this), or verify a human wrote an entry whenever it actually matters. Generation
needs no human judgment to run, but a commit message is written for someone reviewing this PR, not
someone deciding whether to upgrade — it routinely says *what* changed, never *why it matters to an
installer*, which is exactly the distinction `CHANGELOG.md`'s own stated purpose draws.

## Decision

In the context of a changelog whose entire value is judgment a commit message doesn't carry, facing
staleness that nothing catches today, we decided: **CI verifies lockstep, it never generates
prose.** A job compares `rust/Cargo.toml`'s workspace version against the PR's base branch. If the
version is unchanged, the check passes trivially — most PRs don't ship a release. If the version
changed, `CHANGELOG.md` must contain a `## [<new-version>]` heading, or the job fails with exactly
which version is missing. What goes under that heading is still entirely hand-written, still
reviewed like any other prose change, and still following the file's existing format (loosely
[Keep a Changelog](https://keepachangelog.com/)).

## Reversibility

Cheap to add, cheap to remove: one CI job with no effect on anything that doesn't bump the version
field. Fails closed only on the one condition it exists to catch.

## Consequences

- A version bump with no changelog entry now fails CI instead of shipping silently stale.
- A PR that doesn't touch the version number is entirely unaffected — this is not a "changelog
  required on every PR" gate, which would either get bypassed constantly or force a changelog entry
  for changes with nothing user-visible to say.
- `CHANGELOG.md` itself is not retroactively backfilled by this ADR; that is separate, explicit work
  (tracked as a known gap, not silently deferred) needed before the next version bump ships clean.
- No dependency on a Node-based changelog tool — the check is a `bash` step in the existing CI job,
  consistent with this repo's Rust-only, Makefile-driven CI stance.
- **Superseded by ADR-29**: lockstep verification caught staleness but still left the changelog
  entry itself hand-reconstructed at release time, from memory, after the motivating PR had already
  merged. ADR-29 moves the note-writing to when the PR is written (a per-PR changeset fragment)
  and keeps the same Rust-only constraint this ADR named, via `knope` rather than a Node tool. The
  `changelog` CI job this ADR describes no longer exists; ADR-29's `changeset` job replaces it.

## References

- `CHANGELOG.md` — the file's own stated purpose, which this ADR enforces rather than restates.
- `.github/workflows/ci.yml` — the `changelog` job.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | Pinned `.github/workflows/ci.yml` by content hash after re-verifying it against the Decision (attested by beauwilliams). **Why:** Re-verified for a Superseded record: the only change to ci.yml is an unrelated changeset-required fix. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` cc0baa44652e -> 3d22f5501990. Reason: Read the diff of each pinned span since the old pin and the claim still holds. .github/workflows/ci.yml: gained the edited and merge_group triggers and a push to main no longer cancels a run in progress, the changelog check the ADR describes is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 3d22f5501990 -> a2b830397530. Reason: Read the diff of each pinned file since the pin taken earlier in this branch (the changes main landed in ADR-98's sharded CI and the milestone Kind amendment) and the claim still holds. ci.yml: the required-check job now passes the toJSON of every needed job to .github/scripts/ci-gate.sh (a failure, a cancellation and a skip all fail it, only changeset may skip on a pull request) where it counted failures and cancellations inline, and the jobs and triggers the record names are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` a2b830397530 -> b738f035984a. Reason: ci.yml: the gate (pinned release) job's ref, version and sha256 moved from v0.3.0 to v0.4.2 (checksum of the v0.4.2 Linux archive); no other line changed, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` b738f035984a -> d6fdad2c5ec6. Reason: the pinned release moves from v0.4.2 to v0.4.4 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, and the version named in the action's examples); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d6fdad2c5ec6 -> fe22a1814fb9. Reason: ci.yml gains the install-script job, which runs scripts/install-test.sh, and the ci job now requires it; the jobs this record relies on are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` fe22a1814fb9 -> 4ea9e5c7cf7d. Reason: the pinned release moves from v0.4.4 to v0.4.5 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, the version named in the action's examples, the README's gate example); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: asserted, actor: agent): re-pinned `.github/workflows/ci.yml` 4ea9e5c7cf7d -> 0912db414050. Reason: the pinned release moves from v0.4.5 to v0.4.6 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, the version named in the action's examples, the README's gate example); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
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
