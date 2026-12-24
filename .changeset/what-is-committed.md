---
default: minor
closes: [BUG-319]
---
Security: `urzua check --base` judges what is committed. A git attribute (`working-tree-encoding`, `ident`, a `filter` driver) can make a checked-out file differ from its commit while git calls it unmodified, and urzua then judged the checkout. A run that read such a file is now `not-run` (exit 2) and names the file and the attribute: take the attribute off records, configuration and pinned evidence. A change of attributes counts as a change of the files whose checkout it alters, so gates on them apply.

Line endings do not count, uncommitted edits are judged as before, and files urzua does not read are not affected. Evidence under a filter driver such as LFS keeps working when only the whole file's hash is pinned.
