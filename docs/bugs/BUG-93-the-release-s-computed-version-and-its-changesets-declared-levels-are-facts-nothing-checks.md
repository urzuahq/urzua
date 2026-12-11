---
Stable-Id: 01M30EGKJNY72B2NMW9GH47HR2
Status: Fixed
Found-in: "Two release defects in one evening, both with the same single symptom"
Realized-by: test:.github/scripts/release-invariants.test.sh@sha256:bad4e928f6ec418e1ddd6595b734597841c20ad2cef881359898e5899f44dad7
---
# 93 — The release's computed version and its changesets' declared levels are facts nothing checks

## What was wrong

Two defects shipped within hours of each other, and neither was caught by anything:

1. **`BUG-92`** -- a release-prep version bump reached `main` through a bugfix PR. The manifest said
   `0.4.0` while the newest tag was `v0.3.0`, so `knope` computed every subsequent release from a
   version that had never been published.
2. **The changeset level.** The consolidated fragment declared `default: minor` while its first line
   read *"Breaking: the config is now `.urzua/config.yaml` at `schema_version: 2`. A `0.3.0` config
   does not load."* Pre-1.0, `knope` maps `major` to a minor bump and `minor` to a **patch** bump, so
   that fragment would have shipped a config-breaking change as `0.3.1` with **no Breaking Changes
   section in the CHANGELOG**. An adopter taking a patch upgrade would get a config that does not
   load, and nothing in the release notes would say so.

Both are facts about the release, and nothing read either. `make ci` has no reason to care what
version the release will be.

## Why nothing caught them

**They had the same single symptom**: `PR #72`'s title changing. It went `prepare release 0.4.0` ->
`0.4.1` -> `0.3.1` over two days as the inputs moved. A title changing quietly on an already-open PR
is not something anyone re-reads, and it was missed twice.

`ADR-49`'s `release-guard.sh` already exists for this family -- `BUG-48` was a changeset naming a
package `knope.toml` did not declare, silently inert, with seven accumulating behind it while
`prepare release` reported success. Its own comment states the principle: *"a guard that has never
been observed failing is indistinguishable from one that cannot fire."* Neither of these facts had a
guard at all.

## The guards

`release-invariants.sh`, wired into `make ci` beside `release-guard`:

1. **With fragments pending, the manifest version must equal the newest tag.** Nothing has been
   released since that tag, so a manifest ahead of it means a prep bump arrived early. Only checked
   while fragments pend: `publish-release` merges to `main` before `knope release` tags, so a
   legitimate window exists where the manifest leads -- and that window always has an empty changeset
   directory.
2. **A fragment whose text describes a breaking change must declare `major`.**

Seven planted cases, each asserted in both directions.

The second guard caught the live defect on its first run against `main`, before `PR #92` had merged --
an unplanted violation. It then caught **its own changeset**, which described breaking changes while
declaring none, so the pattern was narrowed from a keyword mention to a declaration
(`^**Breaking:` or `^Breaking:`, which is how a breaking fragment is actually written). That is the
same wrong-in-both-directions failure `claim.status-agreement` already documents for its closing
verbs, found here within minutes of the guard existing.

## References

- `BUG-92`, one of the two defects, and `BUG-48`, the same family one step earlier.
- `ADR-49`, the release guard this sits beside.
- `ADR-55` -- a guard that cannot fire is a check reporting success without looking.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 1 `test:` locator and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: .github/scripts/release-invariants.test.sh@sha256:8fc2b5758338 Reason: Pinned the files as they are now after checking each against the record it evidences: claim.rs and claim_field.rs still read a changeset's declared closes field as a claim (BUG-66), release-invariants.test.sh still plants a release-prep version bump and an unmatched level and asserts the guards fail, and checks.yml now runs it on the unattended path (BUG-92, BUG-93, BUG-96), new.rs and new_record.rs still take the configured header shape over a template (MILE-1), filename.rs still compares the filename's type prefix and padded number with the H1 (MILE-10), config.yaml still declares config.scope-matches-nothing and checks.yml runs the gate (MILE-106, MILE-110), and header.rs, narrative.rs, pointer.rs, field.rs, fix.rs, the Makefile and checks.yml still read the declared relation field names with relation_field_literals.rs failing on a restated literal (MILE-107, MILE-109). **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/scripts/release-invariants.test.sh` 8fc2b5758338 -> bad4e928f6ec. Reason: release identity fix (task 3114): prepare-release.yml commits as github-actions[bot] in the secret-free job and re-authors as the App's linked <slug>[bot] identity in the token job, checking tree, parent, message and branch are unchanged; publish-release.yml drops its unused local git identity step (knope tags through the API); release-invariants.sh/.test.sh add the check and cases that every workflow git identity is linked to an account. The behaviour each record pins (when a release PR is prepared, what publish verifies and uploads, the version/changeset invariants) is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
