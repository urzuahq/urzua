---
Stable-Id: 01M9Q6NTFFS69TWKEMWN5HART7
Status: Planned
Phase: '1'
Track: schema-governance
Implements:
Blocked-on: —
Priority: P2
---
# 425 — type.dir-matches-nothing does not flag an exempt status the type declares just because no record holds it yet

## What

`section_exemptions_matching_nothing` (`rust/crates/urzua-core/src/rules/section.rs`) reports, under
`type.dir-matches-nothing`, each `sections.exempt_statuses` entry that no record of the type holds. This
milestone narrows that finding: an exempt status the type's own `statuses.values` declares is not reported only
because no record holds it yet. An entry that is not a declared status (a typo, a renamed status) is still
reported, with a message that says it is undeclared.

## Why

An adopter's corpus declares `sections.exempt_statuses: [WontDo]` on its milestone type before any milestone is
`WontDo`, and gets a warning for a configuration that is correct and forward-looking (reported by the central
session's dogfooding, 2026-12-13). `MILE-7` built the finding to catch "a typo, a status that was renamed or
never used". A declared status is neither a typo nor renamed, so the finding is noise there, and it pushes an
adopter to delete a correct exemption or waive the rule. Deciding whether "never used yet" should still be
reported, or reported at `info`, is the design call this milestone makes.

## Done means

- An exempt status that the type declares in `statuses.values` and no record holds produces no
  `type.dir-matches-nothing` warning; a planted-violation test shows the warning on the code before the change.
- An exempt status that the type does not declare is still reported, and the message names it as undeclared.
- SPEC-1's or the rule table's description of the finding matches the narrowed behaviour.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-13 | Filed as Planned from a dogfooding report relayed by the central session: a declared, not-yet-used exempt status is warned about. | **structural** |
