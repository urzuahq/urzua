---
default: minor
closes: [MILE-376]
---

`urzua init --types` offers a `milestone` profile beside `adr`, `rfc`, `spec` and `prd`. It writes the type out as visible configuration (statuses `Planned`, `InProgress`, `Done` and `WontDo`, the `MILE` id prefix, a revision log, a required `Done means` section, `Implements`, `Depends-on` and `Blocks` as pointer fields and `Blocked-on` as a narrative field) with a starter template, so a repository with no records can track planned work without writing the type by hand.
