---
Stable-Id: 01M98DWGN92CMJTBBPSTRHV9YJ
Status: Planned
Phase: '2'
Track: code-health
Blocked-on: —
Priority: P3
---
# 403 — Open-PR numbering lists recursive record directories in one batched git call

## What

List the trees of a recursive record type's directories at many commits in a batched git process, as the non-recursive directories already are, instead of one `git ls-tree -r` per distinct tree.

## Why

`MILE-254` made `files_in_dirs_at_commits` (`rust/crates/urzua-io/src/lib.rs`) list a directory declared `recursive` with one `git ls-tree -r` process per distinct tree, while its doc comment promises batching: one `cat-file --batch-check` and the trees listed once each through `cat-file --batch`. `urzua new` and `identity.open-pr-collision` call it across every local, remote-tracking and pull-request ref, so a repository with many open pull requests that change a recursive directory pays one process per changed tree. Found by the independent review of #720; no repository declares `recursive` yet, so it was filed rather than built.

## Done means

- `files_in_dirs_at_commits` lists every recursive directory's trees in a fixed number of git processes, whatever the number of distinct trees, shown by a test that counts the processes or the batched calls.
- The listing for a recursive directory is unchanged, shown by the tests in `rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs` passing unchanged.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`. **Why:** the independent review of #720 (`MILE-254`) found the per-tree `git ls-tree -r`; the orchestrator asked for it to be filed, not built. | **structural** |
