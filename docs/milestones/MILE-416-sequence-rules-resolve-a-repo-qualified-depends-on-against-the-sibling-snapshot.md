---
Stable-Id: 01M9EAGBZXWBKSFACWEZAHQD9Z
Status: Planned
Phase: '1'
Track: integrations
Implements: RFC-50
Depends-on: MILE-377
Blocked-on: —
Priority: P3
---
# 416 — sequence rules resolve a repo-qualified Depends-on against the sibling snapshot

## What

`sequence.unresolved-blocker` and `sequence.cycle` read a repository-qualified `Depends-on` entry
(`<repo>:<id>`, `RFC-50`) as a reference to a sibling repository's record: it resolves against that
sibling's committed snapshot (`MILE-377`), and is reported as prose only when it is neither a local
nor a qualified reference.

## Why

`urzua roadmap --repo` (`MILE-410`, #787) orders work across repositories by a `Depends-on` written
`<repo>:<id>`. In the same repository, `urzua check` reports that entry under
`sequence.unresolved-blocker` as "is not a record reference, so it orders nothing"
(`rust/crates/urzua-core/src/rules/sequence.rs`). A repository that writes the dependency the roadmap
reads therefore fails its own check. Reported by the pull-request steward after #787 and relayed by
central on 2026-12-09: "a repo writing `Depends-on: <name>:<id>` fails its own urzua check under
sequence.unresolved-blocker ... until RFC-50's snapshot resolution reaches check." `MILE-377` brings
that resolution to `pointer.resolution` and does not name the sequence rules.

## Done means

- A `Depends-on: <repo>:<id>` naming a record in a committed sibling snapshot is not a
  `sequence.unresolved-blocker` finding while that record is open, and is not one once it reaches a success status; an integration test in
  `rust/crates/urzua-cli/tests/` shows both.
- A qualified entry naming a sibling with no snapshot, or a record the snapshot lacks, is a
  `sequence.unresolved-blocker` finding that names the sibling and the id, not "is not a record
  reference"; the same test file shows it.
- `docs/reference/config.md` or `SPEC-2` states how the sequence rules read a qualified entry.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Planned`. **Why:** central's relay of 2026-12-09, quoted in Why: "File a milestone if it isn't tracked"; `MILE-377` covers `pointer.resolution` only. | **structural** |
