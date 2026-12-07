---
Status: Done
Stable-Id: 01M1YKX8WYPDEW5D4M1T1RHVB6
Phase: '1'
Track: release-process
Implements: ADR-45
Blocked-on: —
Realized-by: code:.github/workflows/prepare-release.yml@sha256:a916acc46c5530c5efce898ec955f655fd717ba3b0c72e9f3388d80db725a7b3, code:.github/workflows/publish-release.yml@sha256:4fae5fc9402e12e3003acce62cfad237493debca196c4bede4ac07369a10385c, code:knope.toml@sha256:08a547f0466a1644c3fdf68782538ef13af3535220f7028d460a1b0b25f08f8e
---
# 40 — Cut a release consuming the pending changesets

## What

_Original plan, written while `ADR-29`'s manual `workflow_dispatch` release was in force. `ADR-45` has since replaced it with a reviewable release PR; this milestone now records that as its `Implements`._

Trigger the existing `prepare-release.yml` `workflow_dispatch` to consume all pending
`.changeset/*.md` fragments (14 as of 2026-09-07, up from 13 when this milestone was first written
-- the exact count drifts as work ships, and isn't restated as a fixed number in the title to avoid
that drift making the title itself stale), bump `rust/Cargo.toml`'s version, and compile the real
`CHANGELOG.md` entries for the work shipped since `v0.1.0` (2026-09-05): `fix`, `audit`, `migrate
ids`, `explain`/`graph`, drift detection, header-shape rules, identity verification, the filename
type-prefix + no-padding rename, and the `mile` prefix change.

## Why

`CHANGELOG.md`'s existing `0.1.0` entry says `new`, `audit`, `migrate`, `export`, and `import` all
"exit 2 with not implemented yet" -- false today, since README's own Status table lists all but
`export`/`import` as real. Anyone reading `CHANGELOG.md` right now gets a wrong picture of what the
tool currently does. This is a maintainer-triggered act (ADR-29) -- tracked here rather than run
unilaterally.

## Done means

- A release past `v0.1.0` was cut that consumed the pending `.changeset/*.md` fragments, bumped `rust/Cargo.toml`'s version and compiled `CHANGELOG.md` entries for the work shipped since (`CHANGELOG.md` carries `0.2.0`, `0.2.1` and `0.3.0`). — waived: process-outcome -- the release is a historical event recorded by the tags `v0.2.0`, `v0.2.1` and `v0.3.0`, not by a file: `CHANGELOG.md` and `rust/Cargo.toml` are rewritten by every later release, so a pin on either goes stale at each one
- The release went through the release mechanism `ADR-45` decided (`prepare-release.yml` then `publish-release.yml`), not the `workflow_dispatch` path first planned. — evidence: code:.github/workflows/prepare-release.yml@sha256:a916acc46c5530c5efce898ec955f655fd717ba3b0c72e9f3388d80db725a7b3, code:.github/workflows/publish-release.yml@sha256:4fae5fc9402e12e3003acce62cfad237493debca196c4bede4ac07369a10385c, code:knope.toml@sha256:08a547f0466a1644c3fdf68782538ef13af3535220f7028d460a1b0b25f08f8e

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-02 | `Implements` repointed from `ADR-29` to `ADR-45`. **Why:** `ADR-29` is Superseded and `ADR-45` is the decision now in force for this work; `pointer.target-status` flagged the stale target. | **structural** |
> | 2026-09-16 | `Planned` -> `Done`. **Why:** done twice -- `v0.2.0` consumed twenty accumulated fragments into a 14,380-character changelog, and `v0.2.1` consumed one. The stale `0.1.0` changelog entry this milestone was filed against is no longer the top of the file. Cut through `ADR-45`'s reviewable release PR rather than `ADR-29`'s `workflow_dispatch`, which no longer exists. | **substantive** |
> | 2026-09-07 | Dropped the hardcoded "13" from the title (now "the pending changesets"); noted the count is 14 as of this date in the body instead. **Why:** found live during backlog triage -- the count had already drifted from 13 to 14 with nothing catching it, and hardcoding a transient number into a permanent title guarantees it drifts again. | **structural** |
> | 2026-11-02 | Labelled the body as the original `ADR-29`-era plan. **Why:** review found the body still described a release flow `ADR-45` replaced. | **structural** |
> | 2026-11-04 | `Realized-by` added; `Status` stays Done. **Why:** `status.delivery-agreement` (`MILE-183`) asks a `Done` milestone for delivery evidence; the locators name the code, tests or decision record that deliver it, taken from the changes that built it. | **structural** |
> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. The criteria are those the delivered work met, checked against `Realized-by` and the code; `Status` stays Done. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 5 locators pinned, 5 file-level, 0 scoped. Evidence: CHANGELOG.md@sha256:ba2c27b0cf5b, rust/Cargo.toml@sha256:e3fe29ad3d95, .github/workflows/prepare-release.yml@sha256:0e4d28280d1a, .github/workflows/publish-release.yml@sha256:530bdeeececf, knope.toml@sha256:08a547f0466a Reason: Pinned the files as they are now after checking each against the record it evidences: schema_version.rs, commands/migrate.rs, table.rs and config.yaml still carry the schema version window and the cross-record rules (MILE-34), AGENTS.md still instructs agents to track work in the record types, verify against real runs, never silently rewrite an Accepted decision and not build speculative capability (MILE-36), prepare-release.yml still triggers only on push to main and opens a release pull request with knope.toml and release-guard.sh (MILE-39), section.rs still implements required sections and the y-statement shape (MILE-4, MILE-5), CHANGELOG.md, rust/Cargo.toml and the release workflows still show releases past v0.1.0 consuming changesets (MILE-40), report.rs, action.rs, table.rs and generate-rule-table.py still give every finding a suggested action (MILE-44), report.rs, config.rs and runner.rs still carry the info level (MILE-46), document_model.rs still reads a second corpus's declared model (MILE-51), and the Phase A rule modules, config.yaml and checks.yml still hold the header, pointer, field, filename and supersession rules (MILE-56). **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Done means item 1 moved from evidence on `CHANGELOG.md` and `rust/Cargo.toml` to a `process-outcome` waiver naming the tags `v0.2.0`, `v0.2.1` and `v0.3.0`, and both locators removed from `Realized-by`. **Why:** the two files are rewritten by every release, so each release left this milestone's pins stale and the first claim expiry after it needed a manual re-pin, for a fact (a release past `v0.1.0` was cut) that no later release can change. The mechanism evidence of item 2 (`prepare-release.yml`, `publish-release.yml`, `knope.toml`) is unchanged. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 530bdeeececf -> 0a1fc6e498fb. Reason: the macOS build runner image changed from macos-14, which GitHub retired, to macos-latest, with MACOSX_DEPLOYMENT_TARGET 11.0 set for the macOS build; the Intel Mac build was dropped so a release carries two archives; install.sh now fails clearly on an Intel Mac; nothing else changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 0a1fc6e498fb -> 5e64e08cc31c. Reason: Read the diff of each pinned workflow; no step's behaviour changes. checks.yml: the test and acceptance steps pass matrix.shard to ci-tests.sh through env SHARD instead of an inline expression. ci.yml: the changeset job passes the base ref, pull request number and repository through env instead of inline expressions, and the release-invariants checkout sets persist-credentials: false. publish-release.yml: matrix.target reaches the install, build and package steps through env TARGET, and the build and upload jobs gain timeout-minutes 20 and 5. All for platform workflow-lint R4. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` 0e4d28280d1a -> a916acc46c55, `.github/workflows/publish-release.yml` 5e64e08cc31c -> 65c8a4f2489d. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 65c8a4f2489d -> 4fae5fc9402e. Reason: publish-release.yml: the x86_64 Linux build runs in a rust:1.87.0-bullseye container pinned by digest (glibc 2.31) and a guard step fails the job when the binary needs a glibc newer than 2.31 or no versioned symbol is found; install.sh: the stated glibc minimum is 2.31; nothing else in either file changed (BUG-259) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
