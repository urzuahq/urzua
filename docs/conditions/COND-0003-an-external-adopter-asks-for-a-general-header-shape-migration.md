---
Stable-Id: 01M6NNMGWRZK258M6C5AJT4Z1H
Status: Dropped
---
# COND-0003 — An external adopter asks for a general header-shape migration

## Signal

Met when a real external adopter asks for `urzua migrate header-shape` to convert their corpus to `yaml-frontmatter`. The ask is written down in a record (a milestone, an ADR or an RFC that names the adopter and the ask), and `Met-by` names that record. This repository's own conversion, which is done, does not count, and neither does a hypothetical adopter.

## Why this is a condition

`MILE-23` waited on this in prose (`Blocked-on: a real external adopter asking for it`).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-05 | Filed `Open`. **Why:** `MILE-187`, the first records of the `condition` type (`RFC-48`). A person, not the PR that files it, moves it to `Met` or `Dropped`. | **structural** |
> | 2026-12-15 | `Status` Open -> Dropped. **Why:** the maintainer's act under decision 3885, the maintainer in chat 2026-12-15: "Yes, I'm okay with that ..."; `MILE-23`, the record that waited on it, is `WontDo`. | **structural** |
