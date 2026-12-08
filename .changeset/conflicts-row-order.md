---
default: patch
closes: [BUG-266]
---

`urzua fix --conflicts --apply` keeps the merged-in branch's revision-log rows where that branch has them and adds your branch's rows after them, instead of placing each of your rows by date among theirs. A merge commit whose hook runs `urzua check --base MERGE_HEAD` is no longer blocked by `section.decided-body-changed` on an Accepted record both branches added rows to.
