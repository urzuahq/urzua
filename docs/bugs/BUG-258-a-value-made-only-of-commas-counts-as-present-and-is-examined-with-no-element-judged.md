---
Stable-Id: 01M98DSAN0QVY885DBADHCBB5N
Status: Open
Found-in: 'the independent review of the MILE-381 pull request, 2026-12-07'
Realized-by:
Implements: MILE-401
---
# 258 — a value made only of commas counts as present and is examined with no element judged

## What was wrong

A header value made only of commas, such as `name: ","`, classifies as a present value, so `field.quality` passes it, and `field_values::elements` splits it into zero elements. `field.value-format` and `field.value-not-declared` each count the slot as examined and judge nothing, so they report no finding. A required field can hold junk and read as a clean pass in all three rules. This is the silent no-op class `SPEC-1` names: a check that ran on nothing looks like a check that found nothing.

## Why nothing caught it

Both rules share `field_values::elements`, and no test plants a value with no non-blank element. The fix belongs in that shared mechanism or its callers, once, not in each rule: a value with no element is not a real value, and its slot should not count as examined clean.

## References

- `MILE-381`, which added `field.value-format` over the same element split.
- `MILE-401`, the planned change to how a `field_formats` declaration reads a comma-holding value.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Open`. **Why:** found by the independent review of the `MILE-381` pull request; filed, not fixed in that pull request. | **structural** |
