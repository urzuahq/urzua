---
Stable-Id: 01MAJKREZPW4HR12CMQ8Y1NQFK
Status: Open
Found-in: 'the independent review of pull request 926; the same on main'
Realized-by:
Implements:
---
# 311 — Removing a pin from an item can delete words of the item's text

## What was wrong

`urzua fix --pin --remove` on a pin a Done-means item cites edits the item's whole line, not its evidence clause. When
the item's text quotes the pin in full with a comma beside it, the text loses the pin and the comma, and the run
reports `applied`. With `P` for `code:src/a.rs@sha256:<hash>`:

- `- Uses P, which is old. — evidence: X, P` becomes `- Uses which is old. — evidence: X`.
- `- Uses b, P too. — evidence: X, P` becomes `- Uses b too. — evidence: X`.

With no comma beside the quoted pin the run is refused, though its clause could be edited.

## Why nothing caught it

The tests of `--remove` on an item cite the pin in the evidence clause only.

The fix is to search from the clause's opener to its end, which the item's parsed clause already gives.

## References

- `rust/crates/urzua-core/src/fix/pin.rs`, `locate_removal` and `apply_remove`.
- `BUG-233`: the comma handling this shares.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Open`. **Why:** found by the independent review of pull request 926; it needs a full pin quoted in an item's text, so it is rare, but it loses what a person wrote. | **structural** |
