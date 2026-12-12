---
Stable-Id: 01M9GYZJJ6RQYQJ3MPNBZQ41BE
Status: Planned
Phase: '1'
Track: accountability-identity
Implements:
Depends-on: MILE-375
Blocked-on: —
---
# 419 — The gate action passes --actors-expected on a pull-request run

## What

The gate action (`.github/actions/urzua-gate/action.yml`) passes `--actors-expected` to `urzua check --base` when `actors` is `"true"` and the run has a pull request number, whether or not the actors file was written. A run with `actors: "false"` and a pull request number passes it too, so `expected` fails closed there and the adopter is pushed to turn `actors` on. A merge-queue run, which has no pull request number, passes no flag. An older release rejects the unknown flag, so the action's `actors` input names the first release that has it. A patch for the action is held outside the repository until the maintainer applies it.

## Why

MILE-375 added `require_evidence: expected` and the `--actors-expected` flag to the engine, so a pull-request run with no actors file can fail closed while a merge-queue run and a local run stay `info`. The gate action is the caller that knows which run it is, and it does not pass the flag yet, so `expected` behaves as `false` under the action until it does. The action is a protected path, so this half is built by the maintainer; the change is three lines in the step that writes the actors file.

## Done means

- In `.github/actions/urzua-gate/action.yml`, a run with `actors: "true"` and a pull request number calls `check --base` with `--actors-expected`, and a run with no pull request number calls it without; `make gate-action-test` covers both.
- A run with `actors: "false"` and a pull request number calls `check --base` with `--actors-expected` too, and a helper the step runs that cannot run never leaves a pull-request run unmarked; `make gate-action-test` covers both.
- `docs/reference/ci.md` names the action release that passes the flag.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-10 | Filed as Planned: the gate-action half of MILE-375, which is a protected path. | **structural** |
> | 2026-12-10 | `Depends-on: MILE-375`: the action can pass only the flag the engine has (review of PR #821). | **structural** |
> | 2026-12-10 | Scope widened by the re-review of PR #821: every pull-request run passes `--actors-expected`, with `actors` on or off, so `expected` with `actors` off fails closed instead of behaving as `false`; the maintainer approved "yes to all recommendations" on 2026-12-10, relayed by the orchestrating session. The patch is held outside the repository. | **structural** |
