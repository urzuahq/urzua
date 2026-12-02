---
Stable-Id: 01M8SVHP8EV5ZM7JBJ4XPRJW3S
Status: Planned
Phase: '1'
Track: code-health
Blocked-on: —
---
# 398 — urzua check --stdin-path answers within 1.5 s at p95 on a real corpus

## What

`urzua check --stdin-path` on one record answers within 1.5 s at p95 on this repository's own corpus, by reusing a corpus index cached and keyed on the git tree instead of reading every record on each call.

## Why

garita's RFC-13 judge calls urzua once per proposed edit and budgets 1.5 s per adapter. Measured on 2026-12-01 with 0.4.17, 20 runs on ADR-109 against this corpus: p95 1.93 s (1.89 to 1.94 s), most of it loading every record to resolve pointers. garita's reply: "please file the tree-keyed corpus cache milestone; 1.5 s stays the target. Until the cache ships, RFC-13 gives urzua a 3 s session timeout."

## Done means

- A benchmark in this repository runs `urzua check --stdin-path` 20 times on a record of this corpus and fails if p95 exceeds 1.5 s; CI runs it.
- A test shows the cached run reports exactly what an uncached run reports, and that changing any record, the config or the tree invalidates the cache.
- The cache lives under `.urzua/cache`, which the harness already keeps for itself, and a missing or corrupt cache falls back to a full read with a notice.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** garita's reply to urzua's answers on garita RFC-13, 2026-12-01, asked for this; filed as planned work, not built. | **structural** |
> | 2026-12-02 | Partly delivered in #712, `Status` kept `Planned`. Built: `check --stdin-path` keeps resolved symbol scopes in `.urzua/cache/scope-index.json`, keyed on the SHA-256 of the file text, the resolver and the scope (not on the git tree id: every run hashes the text it reads, which covers an uncommitted work-tree edit and another commit alike); a missing, corrupt or other build's index is a full resolution with an `info` notice. `scripts/bench-stdin-path.py` fails when p95 over 20 runs exceeds 1.5 s (`make ci` runs it); p95 on ADR-109 went from 1.96 s to 0.76 s in the work tree and from 2.08 s to 0.86 s under `--at HEAD`. The cache tests are `rust/crates/urzua-cli/tests/check_scope_cache_integration.rs`. Remains: the first item's "CI runs it", which needs a step in `.github/workflows/checks.yml`, a protected path; the patch is in #712's description. **Why:** an agent may not edit the workflows, so the item is not delivered until the maintainer adds the step. | **structural** |
> | 2026-12-02 | The index moved from `.urzua/cache` to `urzua/scope-index.json` under the git common directory, in #712; the third Done means item still names `.urzua/cache` and is left as written for the maintainer to decide. **Why:** a review of #712 found that `git add -f` can commit an index under `.urzua/cache`, and a `--stdin-path` run in that checkout then read the planted spans (a planted span can make a missing symbol resolve); no commit can write the git directory. The build identity is the hash of the resolver's source and `Cargo.lock`, not the executable's size and modification time. | **structural** |
