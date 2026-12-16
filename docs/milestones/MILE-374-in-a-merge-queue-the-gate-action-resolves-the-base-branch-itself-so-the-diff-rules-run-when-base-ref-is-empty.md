---
Stable-Id: 01M8DXZSHNS4VXGZJB0CGVM9HX
Status: Done
Phase: '1'
Track: integrations
Blocked-on: —
Realized-by: code:.github/actions/urzua-gate/action.yml@sha256:229bd83abea730c5f6979fb41b7f7fa700326a273e362de9ac4003c1e5e2b09d, code:.github/actions/urzua-gate/resolve-base.sh@sha256:1ccdda7a0f3a2ebd1df870e4a76ea8fff46950446080e200a63335294e1f0055, test:.github/actions/urzua-gate/test.sh@sha256:bdf072195e2b689eaabee6302cfbe914505181acfb4df0bd9affa07b59fb2c0c
---
# 374 — In a merge queue the gate action resolves the base branch itself, so the diff rules run when base-ref is empty

## What

When the `base-ref` input of `.github/actions/urzua-gate` is empty and the event is `merge_group`, the action takes the base from `github.event.merge_group.base_ref`, with `refs/heads/` stripped, and runs `urzua check --base origin/<base>` as it does for a pull request. A caller that passes `${{ github.base_ref }}`, as the action's own usage comment shows, gets the diff rules in a merge queue without changing its workflow.

## Why

On a `merge_group` event `github.base_ref` is empty. The action passes `inputs.base-ref` straight to `check-history.sh` and to the `run urzua check` step, which runs the base check only `if [ -n "$BASE_REF" ]` (`action.yml`). So a caller that passes `github.base_ref` gets only the whole-tree check in a merge queue. The diff rules, drift included, are skipped, and the result doesn't say so. This repository's own `checks.yml` already avoids that: its base-branch step falls back to `QUEUE_BASE: ${{ github.event.merge_group.base_ref }}` and strips `refs/heads/`. A caller has to copy that step to get the same result. No caller runs a merge queue today, so the gap is latent. The org orchestrator raised it on 2026-11-27, and it is low priority.

## Done means

- `.github/actions/urzua-gate/action.yml`: with `base-ref` empty on a `merge_group` event, the action runs the base check against `origin/<merge_group base, refs/heads/ stripped>`. A non-empty `base-ref` still wins. — evidence: code:.github/actions/urzua-gate/action.yml@sha256:229bd83abea730c5f6979fb41b7f7fa700326a273e362de9ac4003c1e5e2b09d, code:.github/actions/urzua-gate/resolve-base.sh@sha256:1ccdda7a0f3a2ebd1df870e4a76ea8fff46950446080e200a63335294e1f0055
- `.github/actions/urzua-gate/test.sh` covers the resolution: an empty input on a `merge_group` event resolves to the queue's base, an explicit input is kept, and an empty input on any other event stays empty. The test is seen failing before the change. — evidence: test:.github/actions/urzua-gate/test.sh@sha256:bdf072195e2b689eaabee6302cfbe914505181acfb4df0bd9affa07b59fb2c0c
- The `base-ref` input's description and the usage comment at the top of `action.yml` say the action resolves the base itself in a merge queue. — evidence: code:.github/actions/urzua-gate/action.yml@sha256:229bd83abea730c5f6979fb41b7f7fa700326a273e362de9ac4003c1e5e2b09d

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-28 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: .github/actions/urzua-gate/action.yml@sha256:e0b427682f85, .github/actions/urzua-gate/resolve-base.sh@sha256:1ccdda7a0f3a, .github/actions/urzua-gate/test.sh@sha256:38574e3fdf95 Reason: Pinned the action, its base-resolution script and the test that covers it, which deliver this milestone (PR #659) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-11-28 | Delivered by PR #659: the gate action resolves the base itself on a `merge_group` event when `base-ref` is empty (`resolve-base.sh`), a set `base-ref` wins, and `test.sh` covers the three cases; the `base-ref` description and the usage comment say so. All three Done means items are met, so Status is Done. `Realized-by` names the action, the script and the test. | **structural** |
> | 2026-11-28 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: .github/actions/urzua-gate/action.yml@sha256:e0b427682f85, .github/actions/urzua-gate/resolve-base.sh@sha256:1ccdda7a0f3a, .github/actions/urzua-gate/test.sh@sha256:38574e3fdf95 Reason: Pinned the evidence clauses of the Done means items to the action, its script and the test (PR #659) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/action.yml` e0b427682f85 -> 73b0d77511a5, `.github/actions/urzua-gate/test.sh` 38574e3fdf95 -> 9c840c120c72. Reason: BUG-245: action.yml's run urzua check step moves into run-check.sh (set +e; a step that cannot start records exit 2) and report findings gains if: always() && dir != ''; test.sh adds four run-step tests under bash -e -o pipefail. Base resolution, installer, actors, rendering and commenting are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/action.yml` 73b0d77511a5 -> 8b2fd3ef9592, `.github/actions/urzua-gate/test.sh` 9c840c120c72 -> fd033360713f. Reason: action.yml: input descriptions only (actors explains require_evidence expected and that every pull-request run passes --actors-expected; pr-number notes issue_comment/workflow_run; example version v0.4.7 -> v0.4.23), steps unchanged; test.sh: added run-step cases for --actors-expected in run-check.sh (MILE-419), existing cases unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` fd033360713f -> a8aad8eb9938. Reason: run-check.sh and test.sh: one comment each drops its '(MILE-375)' citation (published path; adopters cannot resolve our record ids); no code or test case changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/action.yml` 8b2fd3ef9592 -> 229bd83abea7, `.github/actions/urzua-gate/test.sh` a8aad8eb9938 -> bdf072195e2b. Reason: action.yml: new skip-rules input passed to run-check.sh as SKIP_RULES; test.sh: four added skip-rules cases **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
