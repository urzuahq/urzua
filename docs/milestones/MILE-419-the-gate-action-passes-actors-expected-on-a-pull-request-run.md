---
Stable-Id: 01M9GYZJJ6RQYQJ3MPNBZQ41BE
Status: Done
Phase: '1'
Track: accountability-identity
Implements:
Depends-on: MILE-375
Blocked-on: —
Realized-by: code:.github/actions/urzua-gate/run-check.sh@sha256:6fffeb787a76af0eae3c6a976bfba8b6567d52b7aa7085f2e1af8feae9f31bc0, test:.github/actions/urzua-gate/test.sh@sha256:a8aad8eb9938756dbc6f2ee40e8dd4d0010163d64a205fc30b63dc0fceb0fa6c
---
# 419 — The gate action passes --actors-expected on a pull-request run

## What

The gate action (`.github/actions/urzua-gate/action.yml`) passes `--actors-expected` to `urzua check --base` when `actors` is `"true"` and the run has a pull request number, whether or not the actors file was written. A run with `actors: "false"` and a pull request number passes it too, so `expected` fails closed there and the adopter is pushed to turn `actors` on. A merge-queue run, which has no pull request number, passes no flag. An older release rejects the unknown flag, so the action's `actors` input names the first release that has it. A patch for the action is held outside the repository until the maintainer applies it.

## Why

MILE-375 added `require_evidence: expected` and the `--actors-expected` flag to the engine, so a pull-request run with no actors file can fail closed while a merge-queue run and a local run stay `info`. The gate action is the caller that knows which run it is, and it does not pass the flag yet, so `expected` behaves as `false` under the action until it does. The action is a protected path, so this half is built by the maintainer; the change is three lines in the step that writes the actors file.

## Done means

- In `.github/actions/urzua-gate/action.yml`, a run with `actors: "true"` and a pull request number calls `check --base` with `--actors-expected`, and a run with no pull request number calls it without; `make gate-action-test` covers both. — evidence: code:.github/actions/urzua-gate/run-check.sh@sha256:6fffeb787a76af0eae3c6a976bfba8b6567d52b7aa7085f2e1af8feae9f31bc0, test:.github/actions/urzua-gate/test.sh@sha256:a8aad8eb9938756dbc6f2ee40e8dd4d0010163d64a205fc30b63dc0fceb0fa6c
- A run with `actors: "false"` and a pull request number calls `check --base` with `--actors-expected` too, and a helper the step runs that cannot run never leaves a pull-request run unmarked; `make gate-action-test` covers both. — evidence: code:.github/actions/urzua-gate/run-check.sh@sha256:6fffeb787a76af0eae3c6a976bfba8b6567d52b7aa7085f2e1af8feae9f31bc0, test:.github/actions/urzua-gate/test.sh@sha256:a8aad8eb9938756dbc6f2ee40e8dd4d0010163d64a205fc30b63dc0fceb0fa6c
- `docs/reference/ci.md` names the action release that passes the flag. — evidence: code:docs/reference/ci.md@sha256:2cb62c2ab40fb806100d8101919426d877cdb1b61f49975f84269fee9705fa1a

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
