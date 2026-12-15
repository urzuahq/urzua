---
Stable-Id: 01M7FVZRQVDJTPKNY9NZND93ZB
Status: Planned
Phase: '2'
Track: code-health
Blocked-on: null
Priority: P3
---
# 247 — The parsers are fuzzed

## What

Add fuzz targets for the header parser, the config loader, the locator parser and the harness JSON parser, and run them on a schedule.

## Why

the audit of 2026-11-15 found deep tests but no fuzzing; these four parsers read input an agent or contributor controls.

## Done means

- Four fuzz targets exist and a scheduled CI job runs each for a stated time.
- Every crash found is fixed with a regression test, and the corpus is kept in the repository.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; internal structure with no adopter-visible behaviour and not on SPEC-1's Phase 1 exit. | **structural** |
