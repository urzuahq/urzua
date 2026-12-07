---
Stable-Id: 01M98CPF333PCTHRTCZBA0R3VY
Status: Planned
Phase: '1'
Track: schema-governance
Blocked-on: —
---
# 401 — A field format can judge a whole value that holds a comma

## What

Let a `field_formats` declaration judge a field's whole value instead of each comma-separated element, so a length limit or pattern on prose applies to the prose as a whole.

## Why

`MILE-381` judges each element of a comma-separated value, as `field_values` does. That is right for a list field such as tags, but a scalar of prose is split at every comma: a 1100-character `description` holding a comma passes a `max_length: 1024`, because each part is shorter. The Agent Skills format's 1024-character `description` limit, the case `RFC-52` names, is exactly this. The split also gives a false positive on `pattern`: `description: Reads PDFs, fast` with `pattern: '^[A-Z]'` reports that 'fast' does not match, although the description begins with a capital letter. The header reads a YAML list and a comma-holding scalar as the same text, so telling them apart, or declaring the unit, is a design call, not a correction.

## Done means

- A record type can declare that a field's format applies to its whole value; a `description` of 1100 characters holding a comma is then a `field.value-format` finding under `max_length: 1024`, shown by an integration test.
- Under the same declaration, `description: Reads PDFs, fast` with `pattern: '^[A-Z]'` is not a `field.value-format` finding, shown by the same integration test.
- A field declared without it keeps `MILE-381`'s per-element judging, shown by the same test.
- The configuration reference and `SPEC-3` document the choice.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`. **Why:** found while building `MILE-381`, whose Done-means asks for per-element judging; the gap is left for a decision. | **structural** |
> | 2026-12-07 | Widened: the Why and a Done means item add the `pattern` false positive (`description: Reads PDFs, fast` against `^[A-Z]` reports 'fast'). `Status` unchanged. **Why:** found by the independent review of #721; this widens the record from evidence, not from a maintainer scope change. | **structural** |
