---
Stable-Id: 01M8RD0R69H5T5SMA8TX5EJT7T
Status: Fixed
Found-in: "urzua-gate on release 0.4.17, a consuming repository's pull request whose check had a blocking finding, 2026-12-01; reported through the org orchestrator and checked against action.yml the same day"
Realized-by: test:.github/actions/urzua-gate/test.sh@sha256:f5af91596a809d0d7b6b8d1ac8d779f7dbf3daa2e15468ac52da5712d4f599f1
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
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: .github/actions/urzua-gate/test.sh@sha256:9c840c120c72 Reason: test.sh runs the gate's check step under bash -e -o pipefail with a urzua that exits 1, and checks check_code, base_code, dir and a failing comment; the fix ships in run-check.sh (set +e) and action.yml (report if: always()) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` 9c840c120c72 -> fd033360713f. Reason: test.sh: added run-step cases that run run-check.sh with a fake urzua and assert --actors-expected reaches check --base on every pull-request run (actors on/off, API failure, unrunnable helper) and not on a merge-queue run (MILE-419); existing cases unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` fd033360713f -> a8aad8eb9938. Reason: run-check.sh and test.sh: one comment each drops its '(MILE-375)' citation (published path; adopters cannot resolve our record ids); no code or test case changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` a8aad8eb9938 -> bdf072195e2b. Reason: test.sh: adds four skip-rules cases (narrowed rule list, unset runs unrestricted, unknown rule id recorded as not run, skipping every rule recorded as not run) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` bdf072195e2b -> 0cea617c1ea1. Reason: the gate action passes the base branch as refs/remotes/origin/<branch> instead of origin/<branch>: run-check.sh and action.yml, the name test.sh expects, and ci.md where it quotes the command; the steps, inputs and results these records describe are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` 0cea617c1ea1 -> f5af91596a80. Reason: test.sh: cases for the as-of input added; the existing cases are unchanged (BUG-326). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
