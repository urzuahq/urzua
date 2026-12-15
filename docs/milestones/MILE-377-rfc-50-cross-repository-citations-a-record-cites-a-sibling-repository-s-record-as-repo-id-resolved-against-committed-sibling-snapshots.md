---
Stable-Id: 01M8JAZE20EXNM7KQAP1HZN25B
Status: Planned
Phase: '1'
Track: integrations
Implements: RFC-50
Blocked-on: —
Priority: P2
---
# 377 — RFC-50 cross-repository citations: a record cites a sibling repository's record as repo:id, resolved against committed sibling snapshots

## What

A record cites another repository's record as `<repo>:<id>`. `check` resolves the reference against that sibling's snapshot, committed at `.urzua/siblings/<name>.json`, and a refresh command writes the snapshot from the sibling's export. This is the cross-repository citation part of `RFC-50` (sections 2, 3, 9 and 9a). Its export and board parts are `MILE-361` and `MILE-362`.

## Why

`RFC-50` is Accepted, but the engine has no sibling or snapshot code, and no milestone planned the citation part. On 2026-11-29 the org site repository was planned to keep its own records and to cite this repository's `MILE-70`. Today it can do that only with a URL, which nothing checks. A bare `MILE-70` there would be read as the site's own record and reported as dangling. In the other direction, `MILE-70`'s item "The format and hosting are decided in an ADR first" cannot be met by an ADR in the site repository, because an item's evidence and its waiver cite resolve only within this repository. Filing this was approved through the org orchestrator the same day ("Yes to filing both milestones as Planned").

## Done means

- An ADR decides the rule's shape that `RFC-50` leaves to it: the snapshot envelope, the refresh command, the pinning-policy option's name and default (section 9a), and the maximum snapshot age's levels.
- A `<repo>:<id>` reference to a record in a committed snapshot resolves, and `pointer.resolution` reports the target's status. A reference to a sibling with no snapshot is a `warn` "not declared", and one to a stub snapshot is counted eligible and unexamined. Integration tests in `rust/crates/urzua-cli/tests/` show each case.
- A refresh command writes `.urzua/siblings/<name>.json` from a sibling checkout named in a local workspace file, and `check` in CI reads only the committed snapshot.
- `docs/reference/config.md` documents siblings, the snapshot file and the qualified reference syntax.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-29 | Filed as Planned. | **structural** |
