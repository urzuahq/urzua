---
Stable-Id: 01MAM6FFJA207TKGD4BW10GPAD
Status: Fixed
Found-in: 'a setup run on urzua 0.5.1'
Realized-by: code:rust/crates/urzua-cli/src/commands/doctor.rs#unchecked_sections@sha256:f8b9ab8beffed7228647385f7b148b6da8e3921119abfff66741cc8723f5b060, test:rust/crates/urzua-cli/tests/checklist_declaration_integration.rs#doctor_warns_of_required_sections_while_their_rule_is_off_or_absent@sha256:b9db84016a7a3e70866aca6f3357dc8244bed1a534cd1e1ca7c4d3551a97fb93
Implements:
---
# 316 — Required sections declared with their rule off are never said to be unchecked

## What was wrong

A record type can list the sections its records must have (`sections.required`). `section.required`, the rule that
reads the list, is off until `rules:` names it. With the list and no such entry, a record without a required section
passes `urzua check`, and neither `check` nor `doctor` said that the list is not applied. A configuration looks
strict and holds nothing (`SPEC-1`, no silent no-op).

## Why nothing caught it

`doctor` already warns of a declared requirement whose rule is off (`declared-entry-rule-off`), for `statuses.require`,
`statuses.forbid` and `statuses.superseded`. Those rules turn on by their declaration, so only an entry that turns
them off was thought of. `section.required` needs an entry to turn on.

## The fix

`doctor` gives the same warning for `sections.required` while its rule is off, by an entry or by default, and names
the entry to add. The rule's default is unchanged.

## References

- `SPEC-15`, `declared-entry-rule-off`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed `Fixed`, with its test in `Realized-by`. **Why:** a setup run found a missing section passing in silence; reproduced on 0.5.1. | **structural** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: code:rust/crates/urzua-cli/src/commands/doctor.rs#unchecked_sections@sha256:f8b9ab8beffe, test:rust/crates/urzua-cli/tests/checklist_declaration_integration.rs#doctor_warns_of_required_sections_while_their_rule_is_off_or_absent@sha256:b9db84016a7a Reason: the fix and its test, read and run on this branch **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
