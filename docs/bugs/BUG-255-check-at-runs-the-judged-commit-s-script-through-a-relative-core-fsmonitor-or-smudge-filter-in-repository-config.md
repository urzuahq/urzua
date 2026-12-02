---
Stable-Id: 01M8VGS1AYGJ1NQ5HSGDHKECS7
Status: Open
Found-in: "An independent review of pull request 709 (MILE-399, check --stdin-path --at) at fa47e97f, 2026-12-02"
Realized-by:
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
> | 2026-12-02 | Initial record, `Status: Open`. **Why:** found by an independent review of pull request 709 before it merged, and reproduced there; turning filters off conflicts with how evidence pins hash checked-out files, which needs a design call, so it is filed rather than fixed in place. | **structural** |
