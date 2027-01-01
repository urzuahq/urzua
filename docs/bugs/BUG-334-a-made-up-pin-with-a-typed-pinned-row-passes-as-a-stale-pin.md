---
Stable-Id: 01MB7DNCPYYR38Z66JJJ4W1SX1
Status: Open
Found-in: 'the independent review of pull request 959; reproduced on 0.5.6'
Realized-by:
Implements:
---
# 334 — A made-up pin with a typed Pinned row passes as a stale pin

## What was wrong

`diff.pin-changed-unattested` asks that every changed pin has a row the pinning tools write. It compares the row with the
pin, and neither with the file. Two cases, each an edit that also moves the record to `Fixed`:

| The edit adds | Editor hook | `urzua check --base` |
|---|---|---|
| a hash that no version of the file has, and a `Pinned` row typed to fit it | let through, with the warning `embodiment.pin-stale` | the same warning: exit 1 with `fail_on: warning`, as in this repository; exit 0 with `fail_on: error` |
| the file's real hash, and a `Pinned` row typed or copied by hand, naming anyone as its author | let through, nothing said | nothing said, exit 0 with either setting |

In the first case the warning says the evidence "changed since it was pinned". It was never pinned. So in a repository
that does not fail on warnings, a record can reach `Fixed` on evidence nobody hashed.

The second is a limit `SPEC-2` states ("What a typed row can and cannot do"): a typed row has the same trust as a reason
typed into the command, and the reviewer sees it. What the reviewer is not shown is that a first pin was added: the
notice `pins-replaced-or-removed` leaves first pins out.

**Proposed, to be decided before it is built:**

1. A made-up hash is an error. The pinning tools hash the file as it is, so a pin that an edit adds or changes must match
   the file at that moment: the editor hook can refuse it. In `check --base`, a pin added or changed since the base must
   match the file at the head or at a commit of the branch; one that matches none is an error under
   `diff.pin-changed-unattested`. A pin that was right and whose file changed later stays the warning it is. Where a
   branch was squashed and the commit that matched is gone, the way out is a re-pin.
2. The copied row stays allowed, since no check can tell it from a real one without a signature. `check --base` lists
   first pins in its notice too, so a reviewer sees them.

## Why nothing caught it

The tests that run the command type a pin without a row, or a row that names another change. The rule's unit tests pair
made-up hashes with fitting rows, but the rule never reads the file, so nothing there looked wrong. This repository fails on warnings, so its own pull requests stop at the first case.

## References

- `SPEC-2`, `diff.pin-changed-unattested` and `embodiment.pin-stale`; `BUG-333`, found beside it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2027-01-01 | Filed `Open`. **Why:** the review of pull request 959 found both cases; they were reproduced on 0.5.6 with each `fail_on` setting. | **structural** |
