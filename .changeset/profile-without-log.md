---
default: patch
closes: [BUG-325]
---
A record made from the built-in `skill` or `command` profile takes `urzua fix --apply`. `urzua init --types skill,command` writes `revision_log: {required: false}` on both types, because their templates carry no revision log. A configuration you already have is not rewritten: add the line `revision_log: {required: false}` to each `skill` and `command` type under `record_types`.
