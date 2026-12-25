---
Stable-Id: 01MAN8BR9YFBGGT26RT3R5WG6Y
Status: Open
Found-in: "the build of pull request 936"
Realized-by:
Implements:
---
# 322 — The commit named for a decider table is not always one that holds it

## What was wrong

`status.decider-group-needed` gives, as `authority_rev`, the commit the `authority` table was read from, and `urzua judge`
prints it as `resolved_at`. It is always the merge base (or the commit judged against). Where that commit has no
configuration at the path the caller names, urzua judges by the base's default configuration instead, and that file can be
a link that leads out of the repository. The table is then read from the file outside, and the finding still names the
commit, which holds a link and not the table.

The `needs` of `diff.decider-required` (`MILE-443`) is left out in this case. This rule should do the same: name no commit
that does not hold the table.

## Why nothing caught it

The tests of a configuration outside the repository read what is gated and not the commit named.

## References

- `SPEC-2`, "Finding needs"; `MILE-391`, which added the rule.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-25 | Filed `Open`. **Why:** found while building `MILE-443`, and left out of it because that change does not alter what `urzua judge` prints. | structural |
