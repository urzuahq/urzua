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
