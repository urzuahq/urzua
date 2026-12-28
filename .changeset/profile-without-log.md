---
default: patch
closes: [BUG-325]
---
A record made from the built-in `skill` or `command` profile takes `urzua fix --apply`. `urzua init --types skill,command` writes `revision_log: {required: false}` on both types, because their templates carry no revision log. A configuration you already have is not rewritten: add the line `revision_log: {required: false}` to each `skill` and `command` type under `record_types`.

If a type declares `revision_log: {required: false}`, `urzua fix --apply` and `urzua supersede --apply` now append their revision row to a record that has a log; before, they wrote none. A record of such a type whose log has no table to append to is refused. A record with no log is still written without a row, and the report has a `revision-log-absent` notice that names it.
