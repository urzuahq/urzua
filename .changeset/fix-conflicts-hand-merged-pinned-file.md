---
default: patch
closes: [MILE-342]
---

`urzua fix --conflicts --apply` now resolves a conflicted record whose pinned file git itself could not merge and you merged by hand. Whether git could not merge it is read from git's own state (the file is still unmerged, or `git ls-files --resolve-undo` lists it once staged). Once the file carries no conflict marker line (staged or not; a marker is a run of at least the file's `conflict-marker-size`, 7 unless a git attribute sets it), each pin both branches re-pinned is recomputed from the file as you merged it, and the row it writes says the file was merged by hand. A file that still carries a conflict marker, including one left half resolved, is refused, naming it. A file git merged cleanly and you then edited is still refused, as before, and so is a file a merge driver such as `merge=union` merged to something a plain `git merge-file` would not give, edited or not. A refusal for a conflict marker names the file and line of the first one. Run with `--apply` and neither `--ids` nor `--force`, the command writes nothing and its answer lists the conflicted records and a `next_action` that resolves them.
