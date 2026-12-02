---
default: patch
closes: [BUG-256]
---

`urzua check --stdin-path` is faster: on this repository's own corpus, one record is judged in about 0.75 s instead of 1.95 s (0.86 s instead of 2.05 s with `--at`). Symbol scopes a run resolved are kept in `urzua/scope-index-<build>.json` under the repository's git directory (shared by its worktrees, out of reach of any commit, one file per build, the four most recently used kept), keyed on the SHA-256 of the file text, the resolver and the scope, so an edited file or a changed resolver is always resolved again. An index written by a build with a different resolver or dependency versions is not read; a missing, corrupt or other build's index means a full resolution with an `info` notice (`cache.scope-index`), and the index is rebuilt. Each file's text is hashed once per run, its confinement checked once per path, and a proposal that adds no record no longer lists the files of every fetched pull-request ref.
