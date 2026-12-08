---
Stable-Id: 01M9AYGKEZBKHSTFF35PJSEE77
Status: Open
Found-in: the review of pull request 755 (`BUG-263`), where a pending merge in which both sides edited `.urzua/config.yaml` and git merged it without a conflict is charged by `check --base MERGE_HEAD` with the branch's whole change to that file
Realized-by:
Implements:
---
# 264 — check --base MERGE_HEAD charges a file both sides edited with the branch's whole change to it

## What was wrong

`BUG-263` charges a pending merge, judged against one of its merge heads, only with the files whose working-tree content differs from every parent of the merge commit. The comparison is by whole file. When the branch and the branch merged in both edited one file, in different places, git merges it without a conflict, and the result equals neither parent: the file is charged, and with it everything the branch changed in it since the fork, though the merge commit itself changed nothing there that either side had not already made. A branch that edited a protected path, such as `.urzua/config.yaml`, merging a main that also edited it, still fails `diff.decider-required` for an agent committing the merge.

## Why nothing caught it

The tests `BUG-263` added merge a branch whose own change and main's change touch different files, or the same file with a conflict resolved by hand. None merges a file both sides edited cleanly.

## References

A possible direction, not decided: do not charge a path whose working-tree content equals the result of git's automatic merge of the parents (`git merge-tree`), so only a resolution a person or tool wrote is charged. `SPEC-2` states the whole-file granularity this record describes.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
