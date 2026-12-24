---
default: minor
closes: [BUG-319]
---
Security: a `check --base` run that read a file whose checkout differs from its commit is now refused (exit 2). The error names the file and the reason.

**Who gets a new exit 2.**

- A repository that sets `ident`, `working-tree-encoding` or a `filter` driver in `.gitattributes` on records, the configuration, the issue snapshot or pinned evidence, where it alters the file. Take the attribute off those files and check them out again. Evidence under a filter driver alone, such as LFS, keeps working when only the whole file's hash is pinned.
- A run with `--actors` or `--actors-expected` over a checkout with uncommitted edits to a file it reads, or with a record nobody committed or that is missing. Such a run judges a pushed commit: commit the edit, or leave both flags out for a local run, which judges edits as before.

Line endings do not count, and files urzua does not read are not affected.
