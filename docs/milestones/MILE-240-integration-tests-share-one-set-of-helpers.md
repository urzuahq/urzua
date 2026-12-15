---
Stable-Id: 01M7FVY27CQQCFVVGD9NB5T40E
Status: Planned
Phase: '2'
Track: code-health
Blocked-on: null
Priority: P3
---
# 240 — Integration tests share one set of helpers

## What

Move the repeated test helpers (`git`, `repo`, `run`, `run_urzua`) into the shared test module and delete the copies.

## Why

the audit of 2026-11-15 counted 77 test files defining their own `git` helper, 35 their own `repo`, and 50 their own runner, despite a shared module.

## Done means

- A test fails when an integration test file defines a helper the shared module provides.
- The integration test suite passes with the copies removed.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; internal structure with no adopter-visible behaviour and not on SPEC-1's Phase 1 exit. | **structural** |
