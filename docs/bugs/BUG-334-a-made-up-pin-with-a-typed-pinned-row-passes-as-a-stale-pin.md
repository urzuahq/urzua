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

1. A pin added or changed since the base must match the file, at the head or at a commit of the branch. One that matches
   no version there is an error under `diff.pin-changed-unattested`, whatever the reason, and a re-pin clears it.
   - It can hit a pin that was right: after a squash, after a rebase over a changed file, or where the file was touched
     again before the first commit, the version it matched is gone. It cannot be told from a made-up one, so the message
     says that the pin matches no version on the branch, and does not call it made up.
   - A pin that matches an earlier commit of the branch, and whose file changed later, stays the warning it is.
   - Where the history between the base and the head is cut, as in a checkout of depth 2 or 3 with the base fetched, a
     missing match proves nothing. The rule asks for the full history and does not judge.
   - The editor hook refuses a pin that an edit adds or changes and that does not match the file at that moment. It lets
     the base's own pin be put back, also a stale one: that is the remedy `SPEC-2` gives for a changed hash.
2. The copied row stays allowed, since no check can tell it from a real one without a signature. `check --base` lists
   first pins in its notice too, so a reviewer sees them.

## Why nothing caught it

The tests that run the command type a pin without a row, or a row that names another change. The rule's unit tests pair
made-up hashes with fitting rows, but the rule never reads the file, so nothing there looked wrong. This repository fails on warnings, so its own pull requests stop at the first case.

## References

- `SPEC-2`, `diff.pin-changed-unattested` and `embodiment.pin-stale`; `BUG-267`, the defect beside it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2027-01-01 | Filed `Open`. **Why:** the review of pull request 959 found both cases; they were reproduced on 0.5.6 with each `fail_on` setting. | **structural** |
