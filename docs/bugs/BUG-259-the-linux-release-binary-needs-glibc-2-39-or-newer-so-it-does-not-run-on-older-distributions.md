---
Stable-Id: 01M98EQ4F2Z1S14XHMNAPMV81C
Status: Open
Found-in: v0.4.19
Realized-by:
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
