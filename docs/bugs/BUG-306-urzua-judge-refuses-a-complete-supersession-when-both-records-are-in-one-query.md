---
Stable-Id: 01MAJ1ZVRVNRM21XTBATTH909Q
Status: Open
Found-in: 'the independent review of pull request 923, on types that declare `statuses.superseded`'
Realized-by:
Implements:
---
# 306 — urzua judge refuses a complete supersession when both records are in one query

## What was wrong

`urzua judge` reads a query that proposes both halves of a supersession, the replacement accepted and the old record
superseded, and refuses the old record: "its links lead to no record that was accepted", naming the replacement at
its old status. Each path is judged against the base commit alone, so the other half of the same query is not seen.

`urzua check` blocks a commit that holds only the acceptance, so a caller that sends a base commit, as
`judge.md` asks, and commits what `judge` allows has no order that works. It happens with one link field or two, on a type that declares `statuses.superseded`. The editor
hook is not affected: it judges against the working tree. Judging one path at a time is older than that key; other
rules that need two records to agree are likely to be refused the same way, which was not tested.

## Why nothing caught it

The tests of `judge` propose one record, or records that do not depend on each other.

## References

- `docs/reference/judge.md`: the query and its base.
- `ADR-117`, `MILE-440`: the rule that reads two records.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Open`. **Why:** found by the independent review of pull request 923; it matters before a harness relies on `judge` for paired changes. | **structural** |
