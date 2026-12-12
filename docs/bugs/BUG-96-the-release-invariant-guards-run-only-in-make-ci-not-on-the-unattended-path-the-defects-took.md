---
Stable-Id: 01M30JTRERM7EJHW8BWNP3NC4S
Status: Fixed
Found-in: "Round 11 of the 0.4.0 review, against nine PRs never reviewed in aggregate"
Realized-by: test:.github/scripts/release-invariants.test.sh@sha256:bad4e928f6ec418e1ddd6595b734597841c20ad2cef881359898e5899f44dad7
---
# 96 — The release invariant guards run only in make ci, not on the unattended path the defects took

## What was wrong

`BUG-93` added two guards over facts nothing checked, and wired them into `make ci` only.
`grep -rn 'release-invariants' .github/workflows/` returned nothing.

So they fired when a human ran `make ci` locally -- and the script's own header states why it exists:
*"A title changing on an already-open PR is not something anyone re-reads, so it went unnoticed
twice."* That is the unattended case. `BUG-92` reached `main` through a branch cut from `release`;
no local `make ci` was in that path either.

**A guard that fires only where the failure did not happen is a check reporting success without
looking** (`ADR-55`), which is the class `BUG-93` was written to close.

Now a required CI job, with full history so the tag comparison has something to compare against.

## Also fixed

The version guard treated an undeterminable tag as agreement: with `latest_tag` empty it reported
`invariants hold`. A shallow checkout or a repository without tags would have passed silently.
*"I could not determine the newest tag"* is not *"the versions agree"* -- the distinction `doctor`'s
`ci-wired` check got right in this same release (`BUG-91`). It is a failure now, with its own planted
case.

## Why nothing caught it

`BUG-93` was written and verified by running `make ci`, which is the one context where the guard
does fire. The question "does this run where the defect happened?" was never asked -- and it is the
same question the guard itself asks about `urzua check`.

## References

- `BUG-93`, the guards; `BUG-92`, the defect that reached `main` unattended.
- `BUG-91`, whose `ci-wired` check draws the could-not-tell distinction correctly.
- `ADR-49`, the release guard this sits beside; `ADR-55`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 1 `test:` locator and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: .github/scripts/release-invariants.test.sh@sha256:8fc2b5758338 Reason: Pinned the files as they are now after checking each against the record it evidences: claim.rs and claim_field.rs still read a changeset's declared closes field as a claim (BUG-66), release-invariants.test.sh still plants a release-prep version bump and an unmatched level and asserts the guards fail, and checks.yml now runs it on the unattended path (BUG-92, BUG-93, BUG-96), new.rs and new_record.rs still take the configured header shape over a template (MILE-1), filename.rs still compares the filename's type prefix and padded number with the H1 (MILE-10), config.yaml still declares config.scope-matches-nothing and checks.yml runs the gate (MILE-106, MILE-110), and header.rs, narrative.rs, pointer.rs, field.rs, fix.rs, the Makefile and checks.yml still read the declared relation field names with relation_field_literals.rs failing on a restated literal (MILE-107, MILE-109). **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/scripts/release-invariants.test.sh` 8fc2b5758338 -> bad4e928f6ec. Reason: release identity fix (task 3114): prepare-release.yml commits as github-actions[bot] in the secret-free job and re-authors as the App's linked <slug>[bot] identity in the token job, checking tree, parent, message and branch are unchanged; publish-release.yml drops its unused local git identity step (knope tags through the API); release-invariants.sh/.test.sh add the check and cases that every workflow git identity is linked to an account. The behaviour each record pins (when a release PR is prepared, what publish verifies and uploads, the version/changeset invariants) is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
