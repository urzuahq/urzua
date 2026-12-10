---
default: patch
closes: [MILE-342]
---

`urzua fix --conflicts --apply` now resolves a conflicted record whose pinned file git could not merge and you merged by hand. Once the file carries no conflict markers (staged or not), each pin both branches re-pinned is recomputed from the file as you merged it, and the row it writes says the file was merged by hand. A file that still carries conflict markers is refused, naming it. A file git merges cleanly and you then edited is still refused, as before. Run with `--apply` and neither `--ids` nor `--force`, the command writes nothing and its answer lists the conflicted records and a `next_action` that resolves them.
