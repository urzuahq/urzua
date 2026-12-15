---
Stable-Id: 01M7FVYJNPTR5CY0XQ8AJ8YZK5
Status: Planned
Phase: '2'
Track: code-health
Blocked-on: null
Priority: P3
---
# 242 — Rule ids, variants and record types are typed

## What

Replace the string rule ids, finding variants and record type names with types generated from the rule table and the config, so a misspelt id is a compile error.

## Why

the audit of 2026-11-15 found `Finding.rule` as a string, 95 variant literals tied to the table only by tests, and record type names as plain strings at 58 sites.

## Done means

- A rule id or variant that is not in the rule table does not compile.
- The JSON report is byte-for-byte unchanged, shown by the existing golden tests.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; internal structure with no adopter-visible behaviour and not on SPEC-1's Phase 1 exit. | **structural** |
