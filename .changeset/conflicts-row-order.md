---
default: patch
closes: [BUG-266]
---

`urzua fix --conflicts --apply` keeps the revision-log rows of the side your commit is judged against where that side has them and adds the other side's rows after them, instead of placing rows by date: in a merge the branch you merge in keeps its rows in place, in a cherry-pick, a rebase or a conflicting `git stash pop` the checked-out `HEAD` does. A merge commit whose hook runs `urzua check --base MERGE_HEAD` is no longer blocked by `section.decided-body-changed` on an Accepted record both branches added rows to. A cherry-pick, which the hook judges with `urzua check --base HEAD`, is not blocked either.
