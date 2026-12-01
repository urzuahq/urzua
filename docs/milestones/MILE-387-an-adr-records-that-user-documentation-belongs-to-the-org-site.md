---
Stable-Id: 01M8RCPFG3N50CKRWF46XHSN2X
Status: Planned
Phase: '1'
Track: user-docs
Blocked-on: the org site's own decision record on where user docs live -- this ADR cites it, and it is not yet filed
---
# 387 — An ADR records that user documentation belongs to the org site

## What

Draft an ADR, filed `Proposed` for the maintainer to decide, stating that this project's public user documentation belongs on the org's site, and citing the site's own decision record on documentation. `MILE-70` then points at it.

## Why

`MILE-70` (InProgress) ships user documentation as the project is built, and `docs/reference/` holds it today. The maintainer chose on 2026-11-28 that user documentation belongs to the org site, recorded in this repository as a short ADR for them to accept, relayed through the org orchestrator. Nothing here records that choice yet, and the ADR waits on the site's own record, whose link it must cite.

## Done means

- An ADR filed `Proposed` states where user documentation lives, what stays in `docs/reference/`, and cites the site's decision record by link. Its `Status` is the maintainer's to set.
- `MILE-70` cites the ADR in a revision row.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer asked on 2026-12-01, relayed through the org orchestrator, for every piece of work given to this repository to be written down as a record; this one had none. | **structural** |
