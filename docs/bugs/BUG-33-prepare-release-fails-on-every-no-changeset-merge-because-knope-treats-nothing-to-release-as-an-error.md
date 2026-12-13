---
Stable-Id: 01M2MMFX94TCYK8M5H9KQ2VEMW
Status: Fixed
Found-in: 'checking why the prepare-release run that followed PR #37 was red -- knope exited 1 with `releases::no_release`, and #37 was a `no-changeset` PR with nothing to release'
Realized-by: code:.github/workflows/prepare-release.yml@sha256:feeb1717a47e3c3a037051446600256345c95b62db3aba3849977f121731e105
---
# 33 — prepare-release fails on every no-changeset merge, because knope treats nothing-to-release as an error

## What was wrong

`prepare-release.yml` runs on every push to `main`. When the merged change added no
`.changeset/*.md` fragment, `knope prepare-release` exits 1:

```
Running step PrepareRelease(PrepareRelease { allow_empty: false, .. })
Using commits since tag v0.2.0
Error: releases::no_release
  × No packages are ready to release
```

Observed on the merge of PR #37, which carried the `no-changeset` label. The label is the repo's
own sanctioned way of saying "this change has nothing to tell an installer" — and every PR that uses
it honestly now turns the release workflow red.

`SPEC-20` asserts the opposite:

> **No `continue-on-error`**: the workflow's `if:` guard already skips the one expected no-op — its
> own release commit — so anything reaching the knope step is a real failure.

That is false. The guard skips the release commit. It does not skip a `no-changeset` merge, and
`no-changeset` is routine — CI-only changes, docs-only changes, and every record-keeping PR.

## Why nothing caught it

`BUG-27` removed `continue-on-error: true` from this step, correctly: it had been hiding a six-day
release outage. But the removal assumed the only legitimate no-op was the release commit, and that
assumption was written into `SPEC-20` rather than tested. Between `BUG-27` landing and this being
noticed, no `no-changeset` PR merged to `main`, so the case never arose.

The failure direction is right — a false alarm is safer than the silent success `BUG-27` records —
but a workflow that goes red on routine merges trains a reader to ignore it, which is precisely how
`BUG-27`'s outage survived six days. A gate nobody trusts is not a gate.

## The fix

Neither option as originally framed. `allow_empty: true` leaves the subsequent commit/push steps
with nothing to commit, moving the failure one step later. A pre-flight guard counting
`.changeset/*.md` files would be wrong too: knope also releases on Conventional Commits since the
last tag, so "no fragments" is not the same as "nothing to release" — the guard would skip a release
that was genuinely due.

Instead the step runs knope, captures its output, and tolerates **exactly one documented error**:

```sh
out=$(knope prepare-release --verbose 2>&1) && rc=0 || rc=$?
printf '%s\n' "$out"
[ "$rc" -eq 0 ] && exit 0
if printf '%s' "$out" | grep -q 'releases::no_release'; then
  echo "::notice::nothing to release -- no changeset fragment and no releasable commit since the last tag"
  exit 0
fi
echo "::error::knope prepare-release failed (exit $rc)"
exit "$rc"
```

This keeps `BUG-27`'s lesson intact. `continue-on-error` tolerates *every* failure, which is how a
six-day outage stayed invisible. This tolerates one, by name, and everything else fails with its
original exit code — including a future knope that stops emitting `releases::no_release`, which
fails loudly rather than being silently re-swallowed.

The skip emits a `::notice::` rather than passing quietly, so a green run that correctly did nothing
says so — `ADR-29`'s "never a silent skip", applied to the workflow rather than to a job.

Verified against a stubbed `knope` before shipping: success exits 0, `no_release` exits 0 with the
notice, a real failure exits 1, and a non-1 exit code propagates as itself rather than collapsing.

## References

- BUG-27 -- removed `continue-on-error` from this step; this is the cost of that, and the right
  trade, but not a finished one.
- BUG-28 -- the release outage `BUG-27`'s `continue-on-error` had been hiding.
- SPEC-20 -- carries the false claim quoted above; needs correcting alongside the fix.
- ADR-45 -- the two-step release flow this step belongs to.

## Regression test

the branch logic was exercised against a stubbed knope for all four cases -- success, no_release, a real failure, and a non-1 exit -- confirming only no_release is tolerated and other exit codes propagate unchanged; end to end, the merge of this fix is itself a no-changeset merge and must leave prepare-release green

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-16 | Fixed. **Why:** both options this record originally proposed were wrong on inspection -- `allow_empty` moves the failure to the next step, and a fragment-count guard would skip a release genuinely due from Conventional Commits. Tolerating one error by name keeps `BUG-27`'s lesson (never swallow every failure) while removing the false alarm that trains a reader to ignore this workflow. | **substantive** |
> | 2026-09-16 | Initial record, `Status: Open`. **Why:** found by reading the run history while shipping `v0.2.1`, not by any alert -- the red run sat unexamined because nothing distinguishes "failed for a real reason" from "correctly had nothing to do" in this workflow's output. | **structural** |
> | 2026-11-05 | `Regression-test` retired (ADR-84); it named no test, so `Realized-by` is unchanged and the original text is kept under Regression test. **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: .github/workflows/prepare-release.yml@sha256:0e4d28280d1a Reason: Pinned the files as they are now after checking each against the record it evidences: publish-release.yml still builds and uploads the archives itself (BUG-28), new_record.rs still renders only the configured YAML header and new_integration.rs still holds the test that a blockquote template does not override it (BUG-3), waiver.rs is_active still parses Expires as a date (BUG-31), prepare-release.yml still hands knope's nothing-to-release exit to release-guard.sh instead of failing (BUG-33), ci.yml's changeset job still reads the label live (BUG-34), knope.toml still releases from changesets only (BUG-35), main.rs and check_integration.rs still emit doctor as JSON (BUG-4), release-guard.test.sh still plants an unmatched-package fragment and asserts a nonzero exit (BUG-48), field_state.rs still carries the retired placeholder tokens (BUG-5), and generate-rule-table.py and the Makefile rule-table-check target still compare SPEC-2's rule table with the shipped rule set (BUG-52). BUG-29 and BUG-30 are not in this batch because the filename.title-consistency code they cite moved out of rules.rs. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` 0e4d28280d1a -> a916acc46c55. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` a916acc46c55 -> 65ffb0718664. Reason: prepare-release split (decision 1612): knope commits the release locally and a later job pushes it and opens the PR; the pinned files moved with that change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` 65ffb0718664 -> f1c1a61778b5. Reason: release identity fix (task 3114): prepare-release.yml commits as github-actions[bot] in the secret-free job and re-authors as the App's linked <slug>[bot] identity in the token job, checking tree, parent, message and branch are unchanged; publish-release.yml drops its unused local git identity step (knope tags through the API); release-invariants.sh/.test.sh add the check and cases that every workflow git identity is linked to an account. The behaviour each record pins (when a release PR is prepared, what publish verifies and uploads, the version/changeset invariants) is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` f1c1a61778b5 -> feeb1717a47e. Reason: prepare-release.yml: the check-the-release-commit step admits M docs/reference/adopt.md and holds it to the release tag (unchanged with urzuahq/urzua@v<semver> tokens normalised, every token v<version>) (BUG-279); its error message names the adopt page; nothing else in the workflow changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
