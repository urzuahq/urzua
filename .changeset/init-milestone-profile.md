---
default: minor
closes: [MILE-376]
---

`urzua init --types` offers a `milestone` profile beside `adr`, `rfc`, `spec` and `prd`. It writes the type out as visible configuration (statuses `Planned`, `InProgress`, `Done` and `WontDo`, the `MILE` id prefix, a revision log, a required `Done means` section, `Implements`, `Depends-on` and `Blocks` as pointer fields and `Blocked-on` as a narrative field) with a starter template, so a repository with no records can track planned work without writing the type by hand. A milestone may be filed `Planned` or `Done`, and the profile also writes the `Depends-on`/`Blocks` sequencing pair and enables `sequence.cycle`, `sequence.unresolved-blocker` and `sequence.status-agreement` at `warn`, so a dependency cycle is reported.
