---
Stable-Id: 01M8RD0R69H5T5SMA8TX5EJT7T
Status: Open
Found-in: "urzua-gate on release 0.4.17, a consuming repository's pull request whose check had a blocking finding, 2026-12-01; reported through the org orchestrator and checked against action.yml the same day"
Realized-by:
---
# 245 — The gate action's check step exits on a blocking result before recording it, so the report is skipped and the job fails with nothing shown

## What was wrong

In `.github/actions/urzua-gate/action.yml`, the `run urzua check` step declares `shell: bash`. In a composite action GitHub runs that as `bash --noprofile --norc -eo pipefail {0}`, so `-e` is on. The step's own `set -uo pipefail` does not turn it off.

When `urzua check` exits 1 (blocking findings), the line `"$BIN" check >"$out/check.json"` ends the step there:
- `check_code` is never written to `$GITHUB_OUTPUT`, and neither are the `--base` run, `base_code` or `dir`;
- the step fails, and `report findings`, which has no `if:` condition, is skipped as any step after a failure is;
- no annotation, step summary or pull request comment is written, and the `verdict` step (no `if:` either) is skipped too, so the job fails showing only the step's exit code, with no finding or verdict.

Exit 2 ends the step the same way, and so do the step's own `|| exit 2` lines for an unresolvable binary or working directory, which leave nothing for the report either. The action's own comment says "Every run is kept and reported before the verdict is given", and a blocking result is exactly when that matters most.

## Why nothing caught it

`.github/actions/urzua-gate/test.sh` exercises `render.sh` with recorded reports and exit codes. It does not run the composite action's steps, so the shell flags GitHub adds are never in play. No test runs the step with a check that exits 1.

## References

- `.github/actions/urzua-gate/action.yml`: the `run urzua check` step (`shell: bash`, `set -uo pipefail`) and `report findings` (no `if:`).
- `MILE-383` and `BUG-244`. The fix ships in the same guarded change to the gate action.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** reported through the org orchestrator from a reproduction on a consuming repository; confirmed against `action.yml` the same day. | **structural** |
