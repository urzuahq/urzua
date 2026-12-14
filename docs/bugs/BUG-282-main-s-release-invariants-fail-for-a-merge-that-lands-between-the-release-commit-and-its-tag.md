---
Stable-Id: 01M9V7KDNV3WBDCNFV394CESND
Status: Open
Found-in: 'ci runs 49359651553 and 49359665671 on main, 2026-12-14'
Realized-by:
Implements:
---
# 282 — Main's release invariants fail for a merge that lands between the release commit and its tag

## What was wrong

On 2026-12-14 the v0.4.25 release commit (ad1137b) merged to main at 18:23:10. Two pull requests merged seconds
after it (#850 as 7c2d2f7 and #851 as 65315d1), and the `ci` runs for those pushes (49359651553, 49359665671)
failed `release invariants` and `release scripts and leak guard`:

"rust/Cargo.toml says 0.4.25 but the newest tag is v0.4.24, with 1 changeset fragment(s) still pending -- a
release-prep bump has reached this branch ahead of its release (BUG-92)"

Nothing was wrong with either change. `publish release` creates the `v0.4.25` tag after the release commit is on
main (the GitHub Release is dated 18:30:18), and `.github/scripts/release-invariants.sh` compares the manifest's
version with the newest tag. Any push to main between the release commit and its tag sees the manifest one
version ahead and fails as if a release-prep bump had leaked (`BUG-92`), so main shows red for a few minutes
after every release that is followed quickly by another merge.

## Why nothing caught it

The check was written for the leak it guards (`BUG-92`), and its cases only cover a manifest bumped without
a release. No case covers the window between the release commit landing and `publish release` tagging it,
and the window only opens when a second merge lands within those minutes.

The fix needs a design call: for example, accept a manifest one version ahead when the newest commit touching
it is the release commit itself, or run the check after the tag exists.

## References

- `.github/scripts/release-invariants.sh`; `BUG-92`.
- Runs 49359651553 and 49359665671; the release commit ad1137b.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
