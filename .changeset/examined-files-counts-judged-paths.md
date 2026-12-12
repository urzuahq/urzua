---
default: patch
closes: [BUG-277]
---

`urzua check --base <ref>` now counts, in `files_examined` and `examined.files`, the changed paths a diff rule judged, not only the record files it loaded. A pull request that changes no record, only a path an `authority` gate protects (a workflow file, say), used to report `files_examined: 0` and `examined: {files: 0}` even though `diff.decider-required` ran on that path, so a gate that reads `examined` failed it as a check that examined nothing, approved or not. Each file is counted once, so a record that is also a judged changed path is not counted twice, and `examined.files` still equals `files_examined`. `records_read_by_any_rule` still counts records only. The `scope` notice on such a run says how many changed paths a diff rule judged instead of "nothing was examined". A run without `--base` reports the same counts as before.
