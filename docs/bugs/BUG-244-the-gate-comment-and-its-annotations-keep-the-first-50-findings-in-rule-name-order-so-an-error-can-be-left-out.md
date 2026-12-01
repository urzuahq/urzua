---
Stable-Id: 01M8RBYTFG0Y099BJY3BD7GQZX
Status: Open
Found-in: "the review of the pull request that filed MILE-383, 2026-12-01, reading the gate comments on three pull requests named below"
Realized-by:
---
# 244 — The gate comment and its annotations keep the first 50 findings in rule-name order, so an error can be left out

## What was wrong

The urzua gate action's renderer (`.github/actions/urzua-gate/render.sh`) collects a run's open findings with `unique_by([.rule, .file, .line, .message])`, which sorts them by rule name, then keeps the first 50 (`max_rows=50`) for both the comment table and the inline annotations. Level plays no part in the order. When a run has more than 50 findings, an `error` from a rule whose name sorts late is left out of the table and gets no annotation, while 50 `info` rows are shown. #676, #677 and #680 each had over 200 findings, and all 50 rows shown were `info` findings of `embodiment.locator-promotion-candidate`. The gate's verdict is unaffected: the summary line still says the run is blocking. But the finding that blocks it may not appear in the comment or on the diff.

## Why nothing caught it

The renderer's tests use a fixture with three findings (`.github/actions/urzua-gate/fixtures/expected-comment.md`), well under the row limit, so the cut and its order were never exercised with more findings than rows.

## References

- `.github/actions/urzua-gate/render.sh`, the `unique_by` that orders the findings and the `[:$max]` cuts for annotations and table rows.
- `MILE-383`, which lets a repository choose what the comment shows. This bug is about the default order and cut, whatever is declared.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** found by the independent review of the pull request filing MILE-383; checked against `render.sh` the same day. | **structural** |
