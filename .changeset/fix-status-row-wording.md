---
default: patch
closes: [BUG-242]
---

The revision row `urzua fix --apply` writes when it recomputes a `Status` from a record's checklist items no longer says the items "compute to" a tier such as `Specified` beside a written status of `Done`. It now says "lowest evidence tier" for a checklist and "evidence tier" for other evidence, so the row cannot be read as a second computed status.
