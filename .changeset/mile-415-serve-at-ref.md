---
default: patch
closes: [MILE-415]
---

`urzua roadmap` and `urzua board` take `--ref <rev>`: they read the records and the configuration from git objects at that revision instead of the working tree, and under `--serve` they resolve the revision again on every request. The JSON names the revision and the commit it resolved to (`read_at`); a revision that does not resolve is an error naming it. urzua never fetches, so to follow a remote, run `git fetch` on a schedule outside it and serve `--ref origin/main`.
