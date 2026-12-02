---
default: patch
closes: []
---

`urzua check --stdin-path` is faster: on this repository's own corpus, one record is judged in about 0.75 s instead of 1.95 s (0.86 s instead of 2.05 s with `--at`). Symbol scopes a run resolved are kept in `.urzua/cache/scope-index.json`, keyed on the SHA-256 of the file text, the resolver and the scope, so an edited file or a changed resolver is always resolved again. A missing, corrupt or other build's index means a full resolution with an `info` notice (`cache.scope-index`), and the index is rebuilt. Each file's text is hashed once per run, its confinement checked once per path, and a proposal that adds no record no longer lists the files of every fetched pull-request ref.
