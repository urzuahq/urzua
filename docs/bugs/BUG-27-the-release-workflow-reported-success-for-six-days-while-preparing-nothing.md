---
Stable-Id: 01M2M6K1FPPSNSENWWZFRGG4T1
Status: Fixed
Found-in: 'closing out a merge queue -- six PRs merged to main, and the release PR they should have regenerated was still showing a six-day-old diff while every prepare-release run reported success'
Realized-by: code:.github/workflows/prepare-release.yml@sha256:feeb1717a47e3c3a037051446600256345c95b62db3aba3849977f121731e105, code:knope.toml@sha256:f49c5a6635057b16fb070ac1a86dbbd80554f495bbb3c372ca77ae1ec35ebddd
---
# 27 — The release workflow reported success for six days while preparing nothing

## What was wrong

`prepare-release.yml` ran on every push to `main` and reported **success every time**. It had
prepared nothing since 2026-09-10. The release branch sat eleven commits behind `main`, holding a
six-day-old commit, while twenty changesets accumulated unreleased.

The chain, in order:

1. `BUG-0014`'s fix added a `cargo check --offline --manifest-path rust/Cargo.toml --workspace` step
   to `knope.toml`'s `prepare-release` workflow, so the lockfile's workspace-member versions get
   regenerated after `PrepareRelease` bumps `rust/Cargo.toml`.
2. `prepare-release.yml` has **no Rust toolchain step and no cargo registry cache** — unlike
   `ci.yml`, which does `rustup show` plus `Swatinem/rust-cache`. It was written before `knope.toml`
   had a cargo step in it, and nobody revisited the job when one was added.
3. With no populated registry, `--offline` cannot resolve any external dependency. The step failed
   with `error: no matching package named 'serde' found` / `note: offline mode (via '--offline') can
   sometimes cause surprising resolution failures`, cargo exited non-zero, and knope aborted the
   whole workflow at that step — before the commit, the push, and the `CreatePullRequest` that were
   supposed to follow.
4. The step carried `continue-on-error: true`, so the job went green anyway.

`--offline` was chosen deliberately and the reasoning was recorded in `knope.toml`: the step "only
needs to refresh the local path-dependency versions already resolved, never touch external
dependency pins or hit the network." The intent was right; the flag assumed a populated registry
that this particular job never had.

## Why nothing caught it

**The workflow's only signal was its own exit status, and that was configured to lie.** Every
prepare-release run showed a green check. Nothing compared the release branch against `main`,
nothing asserted a PR had been updated, nothing counted unreleased changesets. The one place the
truth was visible was 1,400 lines into a log nobody reads when the badge is green.

This is the failure class this project's own `SPEC-0001` calls non-negotiable — *"a check that finds
nothing must be distinguishable from a check that ran on nothing"* — applied to `urzua check`'s
findings but never to the repository's own CI. `urzua doctor`'s `ci-wired` check asks whether a
workflow *invokes* the tool; no check asks whether a workflow that ran actually *did anything*.

`continue-on-error: true` was added for a real reason: a routine push with no unreleased changesets
makes `PrepareRelease` fail, and the job shouldn't go red for that. But the workflow already has an
`if:` guard for the one expected no-op case, so the flag was redundant belt-and-braces that
converted every real failure into silence.

## The fix

1. `prepare-release.yml` gains `rustup show` and `Swatinem/rust-cache` before the knope step, so the
   job has the toolchain and registry `knope.toml`'s cargo step needs.
2. `knope.toml` drops `--offline`. Not `--locked` either: the lockfile is stale by construction at
   that point — regenerating it is the entire purpose of the step. The existing `Cargo.lock` still
   pins every external version, so the check rewrites workspace members only. Verified directly:
   bumping `rust/Cargo.toml` to `0.2.0` and running the command produced a five-line lockfile diff,
   all five workspace members, no external pin touched.
3. `continue-on-error: true` removed. The `if:` guard covers the expected no-op; anything else
   reaching that step is real and should be red.

## References

- BUG-0014 — added the cargo step whose flag this bug is about; its own fix was correct in intent
  and untested against the job it runs in.
- ADR-0045 — the two-step release mechanism this workflow implements.
- SPEC-0001 — the no-silent-no-op rule, stated for `check` and not yet applied to this repository's
  own workflows.
- `.github/workflows/ci.yml` — the toolchain setup `prepare-release.yml` was missing.

## Regression test

none -- a CI workflow and release-tool configuration defect (a missing toolchain step, an `--offline` flag and a swallowed failure in `prepare-release.yml` and `knope.toml`); no test harness exercises that workflow and a unit test cannot reach it. Verified by running the knope command by hand (see The fix).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-16 | Filed and fixed in the same change. **Why:** found while closing out a six-PR merge queue -- the release PR should have regenerated on every merge and hadn't since it was opened. The diagnosis is worth keeping even though the fix is small: an untested workflow step, a flag whose precondition the job never satisfied, and an error-swallowing setting combined into six days of confident green. | **substantive** |
> | 2026-11-04 | `Regression-test` filled in: the honest `none` form. `Status` is untouched. **Why:** `field.pending` now reads a `Regression-test` placeholder on a `Fixed` bug as a real gap (`MILE-169`), and the `Regression-test` field held a placeholder; it now states the repository's `none -- <reason>` form with the reason the record already gave, since no test can run this workflow. | **structural** |
> | 2026-11-05 | `Regression-test` retired (ADR-84); it named no test, so `Realized-by` is unchanged and the original text is kept under Regression test. **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: .github/workflows/prepare-release.yml@sha256:0e4d28280d1a, knope.toml@sha256:08a547f0466a Reason: Pinned the files as they are now after checking each against the record it evidences: config.rs still reads the YAML config and init.rs still writes it (ADR-52), discovery.rs still carries no diagnostic for a format the tool no longer reads (ADR-54), header.rs still parses the header as one closed structure and reports duplicate keys (ADR-8), main.rs still hands the paths argument to check (BUG-1), report.rs and main.rs still hold the shared Report and emit contract (BUG-19), the corpus-j renamed-record expectation files still exist (BUG-191), tests/common/mod.rs still owns the TempDir that removes fixture directories and the test-no-leak scripts still fail on a leftover (BUG-193), init.rs and migrate.rs still emit JSON reports (BUG-20), report.rs still declares ScopeSource with the SPEC-2 values and discovery.rs maps to it (BUG-25), and prepare-release.yml still fails loudly with the knope.toml release steps behind it (BUG-27). BUG-2 and BUG-23 are not in this batch because the code they cite moved out of rules.rs. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` 0e4d28280d1a -> a916acc46c55. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` a916acc46c55 -> 65ffb0718664, `knope.toml` 08a547f0466a -> b89764aa9249. Reason: prepare-release split (decision 1612): knope commits the release locally and a later job pushes it and opens the PR; the pinned files moved with that change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` 65ffb0718664 -> f1c1a61778b5. Reason: release identity fix (task 3114): prepare-release.yml commits as github-actions[bot] in the secret-free job and re-authors as the App's linked <slug>[bot] identity in the token job, checking tree, parent, message and branch are unchanged; publish-release.yml drops its unused local git identity step (knope tags through the API); release-invariants.sh/.test.sh add the check and cases that every workflow git identity is linked to an account. The behaviour each record pins (when a release PR is prepared, what publish verifies and uploads, the version/changeset invariants) is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `knope.toml` b89764aa9249 -> 60c1c9284e95. Reason: knope.toml gained one versioned_files entry (docs/reference/adopt.md); the release flow, changeset trigger and prepare-release behaviour these records cite are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` f1c1a61778b5 -> feeb1717a47e. Reason: prepare-release.yml: the check-the-release-commit step admits M docs/reference/adopt.md and holds it to the release tag (unchanged with urzuahq/urzua@v<semver> tokens normalised, every token v<version>) (BUG-279); its error message names the adopt page; nothing else in the workflow changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `knope.toml` 60c1c9284e95 -> f49c5a663505. Reason: publish-release.yml: jobs are verify, tag, build, publish; the workflow makes the tag and the release itself, and the release is a draft until both archives are attached; the build job, its glibc check and the verify job are unchanged. knope.toml: the [github] table and the release workflow are removed; versioned files, changelog, changeset rules and prepare-release are unchanged (BUG-220) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
