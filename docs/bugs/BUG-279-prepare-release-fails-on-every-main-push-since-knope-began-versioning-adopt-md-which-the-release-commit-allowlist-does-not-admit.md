---
Stable-Id: 01M9PAQQZMAR0C2BE6W16GPY7D
Status: Open
Found-in: 'prepare-release runs on main after PR #827 (MILE-379) merged, reported by the release domain'
Realized-by:
Implements:
---
# 279 — prepare-release fails on every main push since knope began versioning adopt.md, which the release-commit allowlist does not admit

## What was wrong

PR #827 (`MILE-379`) added `docs/reference/adopt.md` to `knope.toml`'s `versioned_files`, so the release commit
rewrites its `urzuahq/urzua@v<version>` install lines. The publish job of `.github/workflows/prepare-release.yml`
checks the release commit against an allowlist ("check the release commit") that admits only `CHANGELOG.md`,
`rust/Cargo.toml`, `rust/Cargo.lock`, `.urzua/harness.lock` and deleted changesets. Every main push since then
failed that step with `M docs/reference/adopt.md` (runs 48929713381, 48929841563, 48972723842, 49040294687), so
the release PR (#844) stopped being regenerated and v0.4.25 was blocked.

The fix admits `docs/reference/adopt.md` and holds its diff to the release tag the way the manifests are held to
their version lines: with every `urzuahq/urzua@v<semver>` token normalised, the file must be unchanged, and every
such token in the release commit must name the release's version.

## Why nothing caught it

The allowlist lives only in the workflow, and no test runs it, so a change to `knope.toml`'s versioned files is
not checked against it until a real release runs. #827's own CI could not see it either: the release job runs on
main, after the merge.

## References

- `MILE-379`, PR #827; `knope.toml` `versioned_files`.
- `.github/workflows/prepare-release.yml`, the "check the release commit" step.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-12 | Initial record, `Status: Open`. **Why:** the release domain found prepare-release failing on main since #827 merged; the workflow fix is a protected path the maintainer applies. | **structural** |
