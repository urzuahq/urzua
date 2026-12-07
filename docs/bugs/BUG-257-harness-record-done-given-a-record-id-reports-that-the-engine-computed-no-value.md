---
Stable-Id: 01M98CX8BNYVZQCYM8AGGXV9ZE
Status: Open
Found-in: 'closing MILE-381 with urzua 0.4.19 (2026-12-07)'
Realized-by:
---
# 257 — harness record done given a record id reports that the engine computed no value

## What was wrong

`urzua harness record done MILE-381`, with every Done-means item of `MILE-381` evidenced and pinned, printed "the engine computed no value for MILE-381 from its evidence, so nothing was set (add the evidence first ...)". The same command given the record's repo-relative path set `Status: Done`. The step takes a path; given an id it matched no record and reported the miss as missing evidence, which sends the caller to add evidence that is already there. `urzua fix --rebaseline --apply --ids MILE-113` states the same miss plainly ("matched no record"), so the two commands disagree on how an unmatched record is reported.

## Why nothing caught it

No test runs `harness record done` with an argument that names no record path, so a run on nothing reads as a run that computed nothing, the silent no-op class `SPEC-1` names.

## References

- `MILE-381`, whose closing surfaced it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Open`. **Why:** observed while closing `MILE-381`; filed, not fixed in that pull request. | **structural** |
