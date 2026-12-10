---
Stable-Id: 01M8VGS1AYGJ1NQ5HSGDHKECS7
Status: Fixed
Found-in: "An independent review of pull request 709 (MILE-399, check --stdin-path --at) at fa47e97f, 2026-12-02"
Realized-by: test:rust/crates/urzua-cli/tests/check_stdin_at_integration.rs#a_relative_fsmonitor_the_judged_commit_carries_never_runs@sha256:e4e5e42a1afc69df86d08afb25d095d145ed29caa85ad7633e7df017e73d11ff, test:rust/crates/urzua-cli/tests/check_stdin_at_integration.rs#a_relative_smudge_filter_the_judged_commit_carries_never_runs@sha256:48b330783f73270110b82b11693b40718dd51926c72b985bc9dafbc0b5ff3fc9, test:rust/crates/urzua-cli/tests/check_stdin_at_integration.rs#a_relative_required_process_filter_the_judged_commit_carries_never_runs@sha256:230d8e96840970a4dc3eab271cebd2a149cd85df9aba5bcef81b016a1c401f08, test:rust/crates/urzua-cli/tests/check_stdin_at_integration.rs#a_smudge_filter_in_worktree_only_config_never_runs@sha256:41ea10f5f65209450c74cd2b598a82d4a63fc64b672362e5615e7f9359c98278
---
# 255 — check --at runs the judged commit's script through a relative core.fsmonitor or smudge filter in repository config

## What was wrong

`urzua check --stdin-path <path> --at <rev>` checks `<rev>` out into a temporary git worktree and
runs git inside it. When the repository's own config names a command by a relative path, git
resolves that path inside the new checkout. The script that runs is then the one the judged
commit carries, not one the repository trusts.

Reproduced on a fixture with the binary built at fa47e97f:

- **fsmonitor:** commit an `fsm.sh` that appends to a marker file, delete it at HEAD, and set
  `git config core.fsmonitor ./fsm.sh`. `--at <that commit>` ran it six times, from `git
  ls-files`, `git diff --cached` and `reset --hard` inside the checkout.
- **smudge:** set `git config filter.x.smudge ./aaa-sm.sh`, and commit `.gitattributes` (`z.txt
  filter=x`) together with `aaa-sm.sh`. The smudge script ran from inside the checkout.

Hooks no longer run this way: `core.hooksPath` points outside the checked-out tree. That fix
covers hooks only.

## Why nothing caught it

The tests plant hooks only. Nothing runs `--at` against a commit that supplies the script for a
relative command in the repository's config. A fix has to decide how to populate the tree
without smudge while evidence pins still hash the file as checked out (an LFS-tracked evidence
file, for example), so this is filed rather than fixed inside pull request 709.

## References

- Pull request 709: urzua-io's commit checkout module (the `worktree add` call and the git calls
  made inside the checkout).
- Possible directions: `-c core.fsmonitor=false` on every git call made in the checkout, and
  either an attribute source that turns off filters, or reading blobs instead of checking files
  out.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-10 | Hardened after review: the commit's `.gitattributes` are ignored (`attr.tree` set to the empty tree), drivers are listed from inside the checkout before any file is written so worktree-only config is covered, and a failed listing stops the run instead of leaving drivers on. `a_smudge_filter_in_worktree_only_config_never_runs` failed on the first fix and passes. | **structural** |
> | 2026-12-10 | Fixed. **Why:** every git run inside the checkout, `worktree add` included, now gets `-c` settings that turn off `core.fsmonitor`, hooks, `diff.external`, `log.showSignature` and each filter and diff driver the repository's config names, so files are checked out as committed and no command resolves into the judged tree. The design call: a filter-dependent file (an LFS pointer, say) is read and hashed unsmudged under `--at`. The planted tests named in `Realized-by` failed on the old code, the marker script having run. | **structural** |
> | 2026-12-02 | Initial record, `Status: Open`. **Why:** found by an independent review of pull request 709 before it merged, and reproduced there; turning filters off conflicts with how evidence pins hash checked-out files, which needs a design call, so it is filed rather than fixed in place. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: rust/crates/urzua-cli/tests/check_stdin_at_integration.rs#a_relative_fsmonitor_the_judged_commit_carries_never_runs@sha256:e4e5e42a1afc, rust/crates/urzua-cli/tests/check_stdin_at_integration.rs#a_relative_smudge_filter_the_judged_commit_carries_never_runs@sha256:48b330783f73, rust/crates/urzua-cli/tests/check_stdin_at_integration.rs#a_relative_required_process_filter_the_judged_commit_carries_never_runs@sha256:230d8e968409 Reason: planted fsmonitor, smudge and process-filter scripts in the judged commit never run under check --at **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/check_stdin_at_integration.rs#a_smudge_filter_in_worktree_only_config_never_runs@sha256:41ea10f5f652 Reason: adds the worktree-only-config smudge test **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
