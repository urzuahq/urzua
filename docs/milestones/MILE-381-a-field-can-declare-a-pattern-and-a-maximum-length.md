---
Stable-Id: 01M8R8GZTF21SMYNP4V13XB4W6
Status: Planned
Phase: '1'
Track: schema-governance
Blocked-on: —
---
# 381 — A field can declare a pattern and a maximum length

## What

Let a record type declare, per field, a regular expression the value must match, a regular expression it must not match, and a maximum length, judged by one rule.

## Why

`field_values` checks a value against a closed list and nothing else (`docs/reference/config.md`, Record types). A field whose values are open but shaped cannot be judged: a slug that must be kebab-case, a summary with a length limit, a value that must not carry markup. Today each needs a script beside urzua, which is the coexistence `SPEC-1` calls failure, and `MILE-102`'s bar is that whatever a replaced linter checked is expressed in `.urzua/config.yaml` or dropped with a reason. The public Agent Skills format states limits of exactly this kind for its frontmatter: a lowercase hyphenated `name` of at most 64 characters, and a `description` of at most 1024 characters with no XML tags.

## Done means

- A type can declare `pattern`, `forbid_pattern` and `max_length` for a declared field; a value breaking one is a finding naming the field, the value and the declaration it breaks. An integration test shows each, and a value inside all three passes.
- Each element of a list or comma-separated value is judged, as `field_values` judges them.
- An invalid regular expression, or a declaration on a field the type does not declare, is a load error naming it.
- A blank, placeholder or pending value is left to `field.quality` and `field.pending` and is not also reported by this rule.
- The report's population shows how many values were examined, so a declaration that matched no field is not read as a clean pass.
- The configuration reference and `SPEC-3` document the keys, and `SPEC-2`'s rule table lists the rule.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** filed from a review of what a record type cannot yet declare, ordered by the maintainer on 2026-12-01 ("Happy with order, let's mile it out"). | **structural** |
