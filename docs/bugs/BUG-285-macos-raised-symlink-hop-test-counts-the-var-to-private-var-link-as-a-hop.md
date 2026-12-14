---
Stable-Id: 01M9V7SNA9T0C3ZW6HN61G6REN
Status: Fixed
Found-in: 'CI run 49374248285 (the nightly `full` workflow, macOS, shard 2 of 3), 2026-12-14; the same failures on run 49143775579 (2026-12-13)'
Realized-by: test:rust/crates/urzua-cli/src/harness/run.rs#a_raised_symlink_hop_count_follows_a_longer_chain@sha256:b59bdd87e825698b3bf35e20cc0a5e09208c7600d4b95baa7a736c442016cd12
Implements:
---
# 285 — macOS: raised symlink hop test counts the /var to /private/var link as a hop

## What was wrong

The unit test `harness::run::tests::a_raised_symlink_hop_count_follows_a_longer_chain` failed on macOS with `left: None`, `right: Some("/private/var/folders/...")`. The temporary directory is `/var/folders/...`, and `/var` is itself a symlink to `/private/var`, so every link target the test wrote began with a symlink hop; the 45-link chain cost more than the 45 hops the test raised the limit to.

## Why nothing caught it

On Linux the temp directory has no symlinked prefix, so the hop count was exactly the chain length.

## References

- Fix: the test canonicalises its directory before writing the links. Test: `a_raised_symlink_hop_count_follows_a_longer_chain` (it passes on Linux either way; the failure is macOS-only and the cause is read from the CI paths, not reproduced).
- The fix was verified on Linux only; the next macOS nightly `full` run is the real check.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-14 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/src/harness/run.rs#a_raised_symlink_hop_count_follows_a_longer_chain@sha256:b59bdd87e825 Reason: the test proves the helper fix named in the record **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-14 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
