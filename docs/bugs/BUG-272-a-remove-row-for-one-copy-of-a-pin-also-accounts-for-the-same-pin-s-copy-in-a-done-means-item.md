---
Stable-Id: 01M9GQQR1542RGR4SWFSCYQ561
Status: Open
Found-in: the fix for BUG-229, reading the second case it describes, which is not a tier
Realized-by:
Implements:
---
# 272 — a Remove row for one copy of a pin also accounts for the same pin's copy in a Done-means item

## What was wrong

`removed_ok` in `rust/crates/urzua-core/src/rules/pin_attestation.rs` does not consume the `Remove` event it matches. A `--remove` row written for a pin in the `Realized-by` field therefore also accounts for a hand removal of the same pin's copy in a Done-means item, so removing the field's copy with the tool and the item's by hand passes `urzua check --base` with one row. `--remove` leaves an item's copy in place (`still_cited_by_items`), so the item's removal is a second change that has no row of its own.

## Why nothing caught it

No test removes both copies of one pin under a single row. Found while fixing `BUG-229`, which describes this case beside the tier case.

## References

Open. Consuming the event needs a rule for a row that covers a field's duplicate entries, which `--remove` removes together; that is a design call, so it is filed rather than fixed with `BUG-229`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
