---
Stable-Id: 01M9GYZJJ6RQYQJ3MPNBZQ41BE
Status: Done
Phase: '1'
Track: accountability-identity
Implements:
Depends-on: MILE-375
Blocked-on: —
Realized-by: code:.github/actions/urzua-gate/run-check.sh@sha256:fd241b49f864f89edc0d02944946a2ae5ad663b30c7736a0764d34a03c437251, test:.github/actions/urzua-gate/test.sh@sha256:bdf072195e2b689eaabee6302cfbe914505181acfb4df0bd9affa07b59fb2c0c
---
# 419 — The gate action passes --actors-expected on a pull-request run

## What

The gate action (`.github/actions/urzua-gate/action.yml`) passes `--actors-expected` to `urzua check --base` when `actors` is `"true"` and the run has a pull request number, whether or not the actors file was written. A run with `actors: "false"` and a pull request number passes it too, so `expected` fails closed there and the adopter is pushed to turn `actors` on. A merge-queue run, which has no pull request number, passes no flag. An older release rejects the unknown flag, so the action's `actors` input names the first release that has it. A patch for the action is held outside the repository until the maintainer applies it.

## Why

MILE-375 added `require_evidence: expected` and the `--actors-expected` flag to the engine, so a pull-request run with no actors file can fail closed while a merge-queue run and a local run stay `info`. The gate action is the caller that knows which run it is, and it does not pass the flag yet, so `expected` behaves as `false` under the action until it does. The action is a protected path, so this half is built by the maintainer; the change is three lines in the step that writes the actors file.

## Done means

- In `.github/actions/urzua-gate/action.yml`, a run with `actors: "true"` and a pull request number calls `check --base` with `--actors-expected`, and a run with no pull request number calls it without; `make gate-action-test` covers both. — evidence: code:.github/actions/urzua-gate/run-check.sh@sha256:fd241b49f864f89edc0d02944946a2ae5ad663b30c7736a0764d34a03c437251, test:.github/actions/urzua-gate/test.sh@sha256:bdf072195e2b689eaabee6302cfbe914505181acfb4df0bd9affa07b59fb2c0c
- A run with `actors: "false"` and a pull request number calls `check --base` with `--actors-expected` too, and a helper the step runs that cannot run never leaves a pull-request run unmarked; `make gate-action-test` covers both. — evidence: code:.github/actions/urzua-gate/run-check.sh@sha256:fd241b49f864f89edc0d02944946a2ae5ad663b30c7736a0764d34a03c437251, test:.github/actions/urzua-gate/test.sh@sha256:bdf072195e2b689eaabee6302cfbe914505181acfb4df0bd9affa07b59fb2c0c
- `docs/reference/ci.md` names the action release that passes the flag. — evidence: code:docs/reference/ci.md@sha256:6d9563bbaddc96a0e86ec6aba9924c96b383d48c2472d5c29572855545df1d33

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-10 | Filed as Planned: the gate-action half of MILE-375, which is a protected path. | **structural** |
> | 2026-12-10 | `Depends-on: MILE-375`: the action can pass only the flag the engine has (review of PR #821). | **structural** |
> | 2026-12-10 | Scope widened by the re-review of PR #821: every pull-request run passes `--actors-expected`, with `actors` on or off, so `expected` with `actors` off fails closed instead of behaving as `false`; the maintainer approved "yes to all recommendations" on 2026-12-10, relayed by the orchestrating session. The patch is held outside the repository. | **structural** |
> | 2026-12-12 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: code:.github/actions/urzua-gate/run-check.sh@sha256:091287ff85a4, test:.github/actions/urzua-gate/test.sh@sha256:fd033360713f Reason: run-check.sh passes --actors-expected on every check --base run with a pull request number, decided before actors.sh runs; test.sh's run-step cases (actors on, API failure, actors off, unrunnable helper, merge-queue) fail on the action before the patch and pass with it; ci.md names v0.4.23 **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-12 | Delivered: the maintainer applied the gate-action patch (Apply card 3359, commit 0417a13). `run-check.sh` passes `--actors-expected` on every `check --base` run with a pull request number, with `actors` on or off and before `actors.sh` runs, and none on a merge-queue run; `make gate-action-test` covers each case; `docs/reference/ci.md` names `v0.4.23`. All three Done means items are met, so Status is Done. | **structural** |
> | 2026-12-12 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: code:.github/actions/urzua-gate/run-check.sh@sha256:091287ff85a4, test:.github/actions/urzua-gate/test.sh@sha256:fd033360713f, code:docs/reference/ci.md@sha256:4e493d232802 Reason: Done-means evidence clauses: run-check.sh and test.sh for the two run-step items (the flag on every pull-request check --base run, none on a merge-queue run, an unrunnable helper never unmarks it), and docs/reference/ci.md, which names v0.4.23 as the first action release that passes the flag **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/run-check.sh` 091287ff85a4 -> 6fffeb787a76, `.github/actions/urzua-gate/test.sh` fd033360713f -> a8aad8eb9938. Reason: run-check.sh and test.sh: one comment each drops its '(MILE-375)' citation (published path; adopters cannot resolve our record ids); no code or test case changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-21 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/ci.md` 4e493d232802 -> 2cb62c2ab40f. Reason: ci.md: the documented pre-commit framework stanza drops the exit code 3 branch and the local-hooks paragraph no longer mentions the removed key; the gate action text this item pins is untouched **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/ci.md` 4e493d232802 -> dda9f298cb6b. Reason: docs/reference/ci.md: one inputs-table row added for the gate action's skip-rules input; the actors and --actors-expected text this record pins is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/run-check.sh` 6fffeb787a76 -> fd241b49f864, `.github/actions/urzua-gate/test.sh` a8aad8eb9938 -> bdf072195e2b. Reason: run-check.sh: SKIP_RULES narrows the check --base run with --rules to every enabled rule except the skipped ones; an unknown id or empty remainder records base_code=2; test.sh: four added skip-rules cases **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-22 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `docs/reference/ci.md` (Done means item 3) 2cb62c2ab40f and dda9f298cb6b -> 6d9563bbaddc; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
