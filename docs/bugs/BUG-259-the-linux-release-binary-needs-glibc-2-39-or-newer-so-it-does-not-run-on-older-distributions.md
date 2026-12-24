---
Stable-Id: 01M98EQ4F2Z1S14XHMNAPMV81C
Status: Fixed
Found-in: v0.4.19
Realized-by: code:.github/workflows/publish-release.yml@sha256:b1eef1b1e6cf6b4b87cf91e7e1cd543d3d297ebf3ed45864622ef245c1298e50
---
# 259 — The Linux release binary needs glibc 2.39 or newer, so it does not run on older distributions

## What was wrong

The `x86_64-unknown-linux-gnu` release archive is built on the `ubuntu-latest` runner and links against that runner's glibc, so the binary needs glibc 2.39 or newer. On a distribution with an older glibc it fails to start. This was found while drafting a Homebrew formula for `MILE-217`: in a Homebrew Linux image with glibc 2.35, `brew test` (which runs `urzua --version`) failed. `scripts/install.sh` installs the same archive, so the one-line install has the same limit.

## Why nothing caught it

No CI job runs the released Linux binary on an older distribution. The release builds and attests the archive, and nothing checks the oldest glibc it needs against a stated support floor, because no support floor is stated.

## References

- `MILE-217` (one-line install), whose Done means needs the install command to work on Linux x86_64.
- The fix is a change to the release build: an older build image, or a statically linked `musl` target. The release workflow is a protected path.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Open`. **Why:** found while drafting the Homebrew formula for `MILE-217` (decision 1158): the v0.4.19 Linux binary failed `brew test` under glibc 2.35. | **structural** |
> | 2026-12-07 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Implemented` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-07 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: .github/workflows/publish-release.yml@sha256:4fae5fc9402e Reason: BUG-259's fix: publish-release.yml builds the x86_64 Linux binary in a rust:1.87.0-bullseye container (glibc 2.31) and its guard step fails the job when the binary needs a newer glibc **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 4fae5fc9402e -> 8d8decd29082. Reason: release identity fix (task 3114): prepare-release.yml commits as github-actions[bot] in the secret-free job and re-authors as the App's linked <slug>[bot] identity in the token job, checking tree, parent, message and branch are unchanged; publish-release.yml drops its unused local git identity step (knope tags through the API); release-invariants.sh/.test.sh add the check and cases that every workflow git identity is linked to an account. The behaviour each record pins (when a release PR is prepared, what publish verifies and uploads, the version/changeset invariants) is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 8d8decd29082 -> b1eef1b1e6cf. Reason: publish-release.yml: jobs are verify, tag, build, publish; the workflow makes the tag and the release itself, and the release is a draft until both archives are attached; the build job, its glibc check and the verify job are unchanged. knope.toml: the [github] table and the release workflow are removed; versioned files, changelog, changeset rules and prepare-release are unchanged (BUG-220) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
