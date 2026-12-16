---
Stable-Id: 01M9ZRSRHAJ9XTVHNGD7JP79DJ
Rule: diff.pin-changed-unattested
Scope: docs/milestones/MILE-36-write-agents-md-capturing-this-session-s-practices.md
Reason: MILE-36's waived Done item "Each of these is a section an agent reads at session start" drops its AGENTS.md pin, and no tool writes a row for removing one of several pins of the same file (BUG-293)
Expires: 2026-12-31
---
# WAIVER-0063 — MILE-36 drops the AGENTS.md pin of a waived item with no tool row

## What this covers

The `diff.pin-changed-unattested` finding on MILE-36 in pull request 881: "the pin on 'AGENTS.md'
was removed (it was 5e07c425e5d7)". The item that carried that pin is waived with its text kept
(`ADR-96`) under the user's rule "User rule: AGENTS.md stays under 60 lines.", relayed by the org
orchestrator on 2026-12-16. Every other AGENTS.md pin on the record is re-pinned with a
`Re-baselined` row. The removed pin is the waived item's only evidence, so un-pinning it weakens
nothing the record still claims. `urzua fix --pin --remove` cannot write the row (`BUG-293`), so
the finding is waived rather than left to block.

## References

- `BUG-293`, the missing tool path.
- `MILE-36`, its 2026-12-16 waiver and re-baseline rows.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-16 | Initial record. **Why:** pull request 879 waives a pinned MILE-36 item and no tool can attest the removed pin (BUG-293). | **structural** |
> | 2026-12-16 | Corrected the pull request number in the text above from 879 to 881: pull request 879 merged only the `agent-rules.md` half, and the 57-line `AGENTS.md` landed in pull request 881. The revision rows keep what they said. `Expires` shortened to 2026-12-31, so the waiver covers this one finding and lapses before another change to MILE-36 could hide behind it. **Why:** review of pull request 881. | **structural** |
