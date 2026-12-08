---
default: patch
closes: [BUG-263]
---

`urzua check --base MERGE_HEAD` during a pending merge (what the pre-commit hook runs mid-merge) charges the merge only with the paths that differ from every parent of the pending merge commit: the conflict resolutions and whatever the merge itself adds. A branch's own earlier changes, such as a protected path its pull request already had judged, no longer fail `diff.decider-required` when main is merged into it, and main's incoming changes stay uncharged as before.
