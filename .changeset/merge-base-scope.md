---
default: patch
closes: [BUG-263]
---

`urzua check --base MERGE_HEAD` during a pending merge (what the pre-commit hook runs mid-merge) charges the merge only with the files whose content differs from every parent of the pending merge commit: the conflict resolutions and whatever the merge itself adds. A file the branch changed earlier and the merge left as the branch had it, such as a protected path its pull request already had judged, no longer fails `diff.decider-required` or `diff.pin-changed-unattested` when main is merged into it, and main's incoming changes stay uncharged as before. The comparison is by whole file: a file both sides edited, even one git merged without a conflict, differs from both parents and is still charged with the branch's whole change to it (`BUG-264`). A record either side deleted or changed still brings in the records that depend on it, so a reference main adds to a record the branch deleted is still reported. A merged annotated tag counts as the merge head of the commit it tags.
