---
Status: WontDo
Stable-Id: 01M1YN82MMNP7V6P4WB6FK7XKB
Phase: '2'
Track: discoverability
Blocked-on: —
---
# 42 — Auto-generated INDEX.json for fast corpus discovery

## What

A generated `INDEX.json` (or similar) summarizing the corpus -- record type, status, title -- so an agent can query a compact index instead of reading every record.

## Why

`explain`/`graph` already answer "which records govern this file" and "what's the relationship graph," but nothing answers "what exists in this corpus at all" without reading every file. An agent with a large corpus and a token budget needs the cheap, coarse answer before it needs the precise one.

## Forward note: resolving the index's location safely

A cached, disk-persisted artifact like `INDEX.json` is only as correct as the working-copy root it
was resolved against. Resolving that root from an ambient environment variable, or from the current
process's own working directory, is a real, previously-observed way for a multi-worktree or
parallel-branch setup to silently read a stale cache built for a *different* checkout than the one
actually being operated on — neither of those two sources is guaranteed to match the file actually
being read or written.

The robust pattern: derive the root explicitly from the path of the file actually being operated on
(e.g. `git rev-parse --show-toplevel` run with its directory as `cwd`), never from an environment
variable or the calling process's own `cwd`. Whoever builds this milestone should resolve
`INDEX.json`'s location the same way — from the path being checked, not an ambient default — or
invalidate/recompute it per-checkout unambiguously.

Nothing in `urzua-core` has this exposure today (every rule recomputes fresh from the records it's
handed each invocation); this is purely a forward note for a command that doesn't exist yet.

## Done means

- `urzua index` or an equivalent command writes a generated `INDEX.json` listing every record's type, id, status and title.
- A second run changes nothing.
- The location is resolved from the working-copy root passed in, never from an ambient environment variable or the process working directory (a test with two worktrees reads the right cache).
- `check` reports a stale index.
- It is exercised on urzua's own corpus.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-09 | Added a forward note on safely resolving `INDEX.json`'s location relative to the actual working-copy root, not an ambient environment variable or process `cwd`. **Why:** a generalized, previously-observed stale-cache/worktree-resolution bug pattern, surfaced while planning MILE-90 — recorded here since this is the durable home for whoever eventually builds this milestone, not the ephemeral session plan that surfaced it. | **structural** |
> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. Derived from this record's What and Why; `Status` unchanged. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; a discovery or schema extra with no equivalent in the adopter's linter that the plan found. | **structural** |
> | 2026-12-15 | `Status` Planned -> WontDo. **Why:** decision 3885, the maintainer in chat 2026-12-15: "Yes, I'm okay with that ..."; nothing asks for an INDEX.json file; `urzua export` (MILE-115) and the MCP list tool (MILE-29) answer "what exists in this corpus". | **substantive** |
