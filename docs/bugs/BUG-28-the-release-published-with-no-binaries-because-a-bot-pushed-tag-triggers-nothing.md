---
Stable-Id: 01M2M7H44YC7BG9X06VNK35K6N
Status: Fixed
Found-in: 'testing the ADR-0045 release flow end to end for the first time -- v0.2.0 published with a correct changelog and zero attached archives, while v0.1.0 has three'
Realized-by: code:.github/workflows/publish-release.yml@sha256:b1eef1b1e6cf6b4b87cf91e7e1cd543d3d297ebf3ed45864622ef245c1298e50
---
# 28 — The release published with no binaries, because a bot-pushed tag triggers nothing

## What was wrong

`v0.2.0` published successfully: correct tag, correct GitHub Release, a real 14,380-character
changelog compiled from twenty changesets. **Zero attached archives.** `v0.1.0`, released under the
previous flow, carries three (`aarch64-apple-darwin`, `x86_64-apple-darwin`,
`x86_64-unknown-linux-gnu`).

`release.yml` built and uploaded those archives, triggered by `on: push: tags: ["v*"]`. Under
`ADR-0029`'s direct-push flow a human pushed the tag, so the workflow fired. `ADR-0045` replaced that
with a two-step flow where `knope release` creates the tag using `GITHUB_TOKEN` — and **GitHub never
triggers a workflow from a `GITHUB_TOKEN` event**, by design, to prevent recursive runs.

So `release.yml` has not run since 2026-09-05. Nothing reported that. `publish-release.yml`'s own
header comment asserted the opposite:

> the tag push fires the existing tag-triggered release.yml (cross-compiled binaries) unchanged

That sentence was the entire basis for believing binaries still shipped, and it was written from the
mechanism's intent rather than from an observed run.

A second instance of the same root cause surfaced in the same session: the release PR's own `ci` run
sat in `action_required`, because knope pushed the release branch with the same token. It had to be
approved by hand before the PR could merge. `ADR-0045` documents no such step, so the two-step flow
has been carrying an undocumented manual gate since it shipped.

## Why nothing caught it

**Nothing asserted the release was complete.** `knope release` returning success means a release
object exists — not that it can be installed. No step compared the published release against what a
release is supposed to contain, and the one signal that would have shown it (`release.yml`'s run
history, empty since September 5th) is only visible to someone who thinks to look.

This is `BUG-0027`'s shape one layer out, found in the same hour: there, a workflow reported success
while preparing nothing; here, a workflow reported success while publishing something incomplete.
Both passed because the check was "did the step exit zero," never "did the thing that was supposed to
happen, happen."

It also would not have been caught by testing the mechanism in parts. Every individual piece worked:
knope tagged correctly, `release.yml` was valid and had succeeded before, the permissions were right.
The defect lived only in the *coupling* — an assumption about cross-workflow triggering that is
false, stated in a comment, and never exercised until the first real end-to-end run.

## The fix

`publish-release.yml` now owns the whole publish — `verify-ci`, `release`, `build`, `upload` — and
`release.yml` is deleted. One workflow, no cross-workflow trigger to be silently absent:

- **The build matrix and attestation move over unchanged**, and now check out the tag `knope release`
  created rather than a branch head, so a push landing on `main` mid-publish cannot produce binaries
  that disagree with the release they attach to.
- **`verify-ci` checks the release PR's head sha**, not the merge commit. The head has definitively
  finished (it gated the merge); `ci` on the merge commit races this workflow. Same tree either way,
  since the merge is a squash of a PR whose checks passed.
- **The upload job asserts the result**: it reads the release back and fails if fewer than three
  archives are attached. A release that looks published and cannot be installed is the defect this
  record exists for, so it is checked rather than assumed.

`v0.2.0` itself remains binary-less — it is already published, and the fix is forward-looking. Whether
to retro-attach archives to it is a separate call, not made here.

## References

- ADR-0045 — the two-step flow whose tag-creation mechanism this bug is a consequence of; amended to
  record the single-workflow publish and the `GITHUB_TOKEN` trigger constraint.
- ADR-0029 — the superseded direct-push flow, under which the tag-triggered build did fire.
- ADR-0013 — release and distribution; names the cross-compiled archives as the distribution
  mechanism this bug silently removed.
- BUG-0027 — the same "reported success, did nothing" shape one layer earlier in the same pipeline.
- SPEC-0020 — the CI/CD feature area; its workflow inventory no longer lists `release.yml`.

## Regression test

the upload job now asserts the release carries three archives and fails the publish if it does not -- the assertion is the test, and it runs on every release rather than once

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-16 | Filed and fixed in the same change. **Why:** found by running the ADR-0045 flow end to end for the first time -- every part worked in isolation and the coupling between two of them was false, which is exactly the class a parts-level test cannot reach. The assertion added to the upload job is the durable half: it converts "we believe binaries ship" into something that fails loudly when they do not. | **substantive** |
> | 2026-11-05 | `Regression-test` retired (ADR-84); it named no test, so `Realized-by` is unchanged and the original text is kept under Regression test. **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: .github/workflows/publish-release.yml@sha256:530bdeeececf Reason: Pinned the files as they are now after checking each against the record it evidences: publish-release.yml still builds and uploads the archives itself (BUG-28), new_record.rs still renders only the configured YAML header and new_integration.rs still holds the test that a blockquote template does not override it (BUG-3), waiver.rs is_active still parses Expires as a date (BUG-31), prepare-release.yml still hands knope's nothing-to-release exit to release-guard.sh instead of failing (BUG-33), ci.yml's changeset job still reads the label live (BUG-34), knope.toml still releases from changesets only (BUG-35), main.rs and check_integration.rs still emit doctor as JSON (BUG-4), release-guard.test.sh still plants an unmatched-package fragment and asserts a nonzero exit (BUG-48), field_state.rs still carries the retired placeholder tokens (BUG-5), and generate-rule-table.py and the Makefile rule-table-check target still compare SPEC-2's rule table with the shipped rule set (BUG-52). BUG-29 and BUG-30 are not in this batch because the filename.title-consistency code they cite moved out of rules.rs. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 530bdeeececf -> 0a1fc6e498fb. Reason: the macOS build runner image changed from macos-14, which GitHub retired, to macos-latest, with MACOSX_DEPLOYMENT_TARGET 11.0 set for the macOS build; the Intel Mac build was dropped so a release carries two archives; install.sh now fails clearly on an Intel Mac; nothing else changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 0a1fc6e498fb -> 5e64e08cc31c. Reason: Read the diff of each pinned workflow; no step's behaviour changes. checks.yml: the test and acceptance steps pass matrix.shard to ci-tests.sh through env SHARD instead of an inline expression. ci.yml: the changeset job passes the base ref, pull request number and repository through env instead of inline expressions, and the release-invariants checkout sets persist-credentials: false. publish-release.yml: matrix.target reaches the install, build and package steps through env TARGET, and the build and upload jobs gain timeout-minutes 20 and 5. All for platform workflow-lint R4. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 5e64e08cc31c -> 65c8a4f2489d. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 65c8a4f2489d -> 4fae5fc9402e. Reason: publish-release.yml: the x86_64 Linux build runs in a rust:1.87.0-bullseye container pinned by digest (glibc 2.31) and a guard step fails the job when the binary needs a glibc newer than 2.31 or no versioned symbol is found; install.sh: the stated glibc minimum is 2.31; nothing else in either file changed (BUG-259) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 4fae5fc9402e -> 8d8decd29082. Reason: release identity fix (task 3114): prepare-release.yml commits as github-actions[bot] in the secret-free job and re-authors as the App's linked <slug>[bot] identity in the token job, checking tree, parent, message and branch are unchanged; publish-release.yml drops its unused local git identity step (knope tags through the API); release-invariants.sh/.test.sh add the check and cases that every workflow git identity is linked to an account. The behaviour each record pins (when a release PR is prepared, what publish verifies and uploads, the version/changeset invariants) is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 8d8decd29082 -> b1eef1b1e6cf. Reason: publish-release.yml: jobs are verify, tag, build, publish; the workflow makes the tag and the release itself, and the release is a draft until both archives are attached; the build job, its glibc check and the verify job are unchanged. knope.toml: the [github] table and the release workflow are removed; versioned files, changelog, changeset rules and prepare-release are unchanged (BUG-220) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
