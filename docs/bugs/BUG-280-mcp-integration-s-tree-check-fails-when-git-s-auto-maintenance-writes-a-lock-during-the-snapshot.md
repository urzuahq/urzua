---
Stable-Id: 01M9TDV9P3H8HNRXBH6JGQD599
Status: Fixed
Found-in: 'CI run 49177942036 (job 151697160883), on the pull request numbered 848'
Realized-by: test:rust/crates/urzua-cli/tests/mcp_integration.rs#a_write_attempt_is_refused_and_the_tree_is_unchanged@sha256:0c89795ab6edc67e646a04df5cfb58f0d7d89db1c747cd9b2f41f7fe8f74901a
Implements:
---
# 280 — mcp_integration's tree check fails when git's auto-maintenance writes a lock during the snapshot

## What was wrong

`a_write_attempt_is_refused_and_the_tree_is_unchanged` in `rust/crates/urzua-cli/tests/mcp_integration.rs`
failed once in CI (PR #848, run 49177942036, job 151697160883) with "a refused write attempt changed the tree:
['.git/objects/maintenance.lock']". The server wrote nothing. The test hashes the whole fixture directory,
`.git` included, before and after the calls, and the fixture repository was built with git's defaults, so
git's automatic maintenance (`git maintenance run --auto` and auto-gc, which git may start after a commit)
could hold the `maintenance.lock` file in the objects directory while one of the two snapshots was taken.

Reproduction: build the `fixture` repository without the fix and run `git config --get maintenance.auto` in
it; it prints nothing, so auto-maintenance is on. Planting that lock file between the two
snapshots fails the test with the same message as CI. The timing of the background run is what made the CI
failure intermittent.

## Why nothing caught it

`settle` already removed one source of git writing to `.git` on its own (the racily-clean index), but nothing
turned off git's background maintenance, and it runs rarely enough that every local run passed.

## References

- Fix: the `fixture` helper sets `maintenance.auto=false` and `gc.auto=0` when it builds the repository;
  `.git` stays in the comparison, so a real write there is still caught (a planted
  maintenance lock still fails the test).
- Test: `a_write_attempt_is_refused_and_the_tree_is_unchanged` asserts both settings, and failed on the
  unfixed fixture with `left: "" right: "false"`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-14 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/mcp_integration.rs#a_write_attempt_is_refused_and_the_tree_is_unchanged@sha256:0c89795ab6ed Reason: the test asserts the fixture turns off git auto-maintenance and that a refused write leaves the tree, .git included, unchanged **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-14 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
