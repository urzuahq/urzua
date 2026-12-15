---
Stable-Id: 01M9XZ523HQVBX37T0J8JXQQD1
Status: Open
Found-in: 'the v0.4.28 release: the tap workflow refused to run after pull requests 863 and 865 merged between the release PR build and its merge (pr-steward, 4001)'
Realized-by:
Implements: MILE-217
---
# 292 — The Homebrew tap's tree-equality guard trips when any pull request merges between the release PR's build and its merge

## What was wrong

The `homebrew tap` workflow (`.github/workflows/homebrew-tap.yml`, the `resolve` job) refuses to
render the formula unless the release tag's tree equals the release PR head's tree. The release PR
is built from main at one commit. Any pull request that merges to main before the release PR merges
changes the tag's tree, even though `rust/` and the release files are identical. On v0.4.28, pull requests 863
(`.podio/config.yml`) and 865 (ADR-109) merged in that window, so the guard failed. pr-steward ran
the tap by hand with the tag, and the published formula is correct. Merges in that window are
routine, so this trips on most releases.

## Why nothing caught it

The guard compares whole trees, so a records-only or configuration-only merge counts as a release
difference. `homebrew-formula-test` covers rendering the formula, not the workflow's guard, and the
guard was never exercised against a tag whose tree had moved past the release PR head.

## References

The fix: compare only the paths that shape the published binary and formula, which are `rust/`, the
release files and the formula script, rather than the whole tree. It is a protected workflow edit,
so the maintainer applies it. Reported by pr-steward (4001), relayed by the org orchestrator on
2026-12-15. Low priority, because the hand run is the workaround.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Filed `Open`. The tap's tree guard tripped on v0.4.28 because pull requests 863 and 865 merged between the release PR build and its merge. **Why:** pr-steward's report (4001), relayed by the org orchestrator. | **structural** |
