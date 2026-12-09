---
Stable-Id: 01M9E6WMM15Z7P87P7H0XD48HJ
Status: Planned
Phase: '1'
Track: roadmap
Implements: ADR-82
Blocked-on: —
---
# 415 — urzua roadmap --serve and board --serve read records at a git ref with --ref

## What

`urzua roadmap` and `urzua board` take `--ref <rev>`: they read the records and the configuration
from git objects at that revision instead of the working tree, and under `--serve` they resolve the
revision again on every request. urzua never fetches; a fetch run outside it moves the ref.

## Why

On 2026-12-09 central served this repository's roadmap from a checkout that changes only when
someone pulls it, and asked (relayed to this domain, 2026-12-09): "can `urzua roadmap --serve`
follow the remote itself (fetch the default branch on an interval, or a --ref option), so no one
has to pull? That's general for any adopter too." Reading at a revision already exists for
`check --at`; fetching inside urzua would give a read-only, offline tool a network side effect, so
the fetch stays outside it and `--ref origin/main` follows whatever the last fetch brought.

## Done means

- `urzua roadmap --ref <rev>` and `urzua board --ref <rev>` report the records and configuration at
  that revision, not the working tree: a record changed only in the working tree does not appear in
  their output, and an integration test shows it.
- Under `--serve`, each request resolves `<rev>` again: a test that moves the ref between two
  requests sees the second request report the moved revision's records.
- A `<rev>` that does not resolve is an error naming it, not an empty roadmap; the JSON names the
  revision and the commit it resolved to.
- `docs/reference` documents `--ref` with an example that pairs `--ref origin/main` with a scheduled
  `git fetch` run outside urzua.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Planned`. **Why:** central's request of 2026-12-09, quoted in Why, answered by this domain with `--ref` and a fetch outside urzua. | **structural** |
