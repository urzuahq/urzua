---
Stable-Id: 01M9ATPD4TEFF0WAZ26J3TKFJZ
Status: Open
Found-in: "An independent review of MILE-366 items 3 and 6 (harness record's one report), 2026-12-08"
Realized-by:
Implements:
---
# 262 — harness record reports not-run after a step has already written or staged the record

## What was wrong

`urzua harness record` reports `status: not-run` and exits 2 for some failures that happen after
the step has already changed the work tree, so the report says nothing ran when something did:

- `repin` and `reverify`: `fix --rebaseline --apply` or `reverify --apply` rewrites the record,
  then a failing `git add` of it is reported as a refusal (`environment`).
- `done`: `fix --apply` writes the computed `Status` and stages it, then a check that examines no
  record is reported as a refusal (`config`).
- `finish`: the record and the paths `index --apply` regenerated are staged before the same
  no-record refusal, and the scaffold copy, removed only after a passing check, is left behind.

An agent that reads `not-run` as "nothing happened" may retry or report no change, leaving the
written record unreviewed; a second `repin` then finds nothing to re-pin and hides the first write.
Decision 1529 (org status page, 2026-12-08) says "refusal is status not-run, exit 2"; a failure
after acting is not a refusal, and SPEC-2 0.209 lists "a check that examined no record" as one.
Which status and exit code a failure after a write takes is a design call, not yet made.

## Why nothing caught it

The tests of MILE-366 items 3 and 6 cover refusals before any write (an empty reason, an amendment removing a line,
an authority-gated status, no step) and successful steps; no test makes a step fail after its write.

## References

- `rust/crates/urzua-cli/src/harness/record.rs` (the `repin`, `reverify`, `done` and `finish` steps).
- `MILE-366`, `SPEC-2`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Filed `Open`, not fixed: the status a failure after a write should take needs a decision. **Why:** an independent review of MILE-366 items 3 and 6 found it; AGENTS.md's review loop files a finding whose fix means deciding something. | **structural** |
