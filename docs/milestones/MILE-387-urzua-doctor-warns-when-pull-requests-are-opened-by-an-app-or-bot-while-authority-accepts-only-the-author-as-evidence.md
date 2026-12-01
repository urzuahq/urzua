---
Stable-Id: 01M8RD63W4JV66R8ZD8599PZEV
Status: Planned
Phase: '1'
Track: accountability-identity
Blocked-on: —
---
# 387 — urzua doctor warns when pull requests are opened by an App or bot while authority accepts only the author as evidence

## What

`urzua doctor` warns when a repository's workflows open pull requests under an App or bot identity while `authority.evidence` accepts only `pr-author`. Under that combination, a gated change in such a pull request cannot be cleared by a decider's approval: its author is the App, which no decider group names, and an approval by a decider does not count.

## Why

This repository's own release pull requests are opened by an App: `prepare-release.yml` mints a token with `actions/create-github-app-token`, and #678 was authored by `app/urzua-release`. `authority` here declares no `evidence`, so only `pr-author` counts (`rust/crates/urzua-core/src/authority.rs`). A release pull request that touched a gated path, such as `knope.toml` or `.urzua/config.yaml`, would fail `diff.decider-required` with no way for the maintainer to clear it but to re-author the change. The same combination stopped a consuming repository's pull request on 2026-12-01, reported through the org orchestrator. Nothing reports it before it bites.

## Done means

- `urzua doctor` reports a warning naming the workflow file and step for a pull-request-opening step (one that runs `gh pr create`, uses `peter-evans/create-pull-request`, or runs `knope <workflow>` where that workflow in `knope.toml` has a `CreatePullRequest` step; the list kept in one place in the code) whose token is the output of an `actions/create-github-app-token` step or is `github.token` / `secrets.GITHUB_TOKEN`. The token is read from the step's `with.token`, else from `GH_TOKEN` or `GITHUB_TOKEN` in `env` at step, job, then workflow level, else the action's default (`github.token` for `peter-evans/create-pull-request`); what is matched is the value expression, not the variable's name, so `GITHUB_TOKEN: ${{ steps.app-token.outputs.token }}` is an App token, when `authority` declares gates and its `evidence` is absent or only `pr-author`. A step that mints an App token for anything else is not reported. The message names both remedies: add `pr-approver` to `evidence`, or open those pull requests under a person's identity.
- With `evidence` including `pr-approver`, or no `authority` gates, or no such workflow step, doctor reports nothing new. An integration test shows the warning and each silent case.
- The check reads only files in the repository and fetches nothing.
- `SPEC-15` documents the check with a revision row.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** requested through the org orchestrator with the maintainer's answer to its decision page 509 of 2026-12-01 ("a: count my approval"); the case is this repository's App-authored release pull requests. | **structural** |
> | 2026-12-01 | Note, the item text kept: with `evidence` undeclared the default is now `[pr-author, pr-approver]` (`BUG-247`), so the absent case no longer accepts only the author and the warning is for an explicit `evidence: [pr-author]` alone. **Why:** the maintainer's decision 627 (d) of 2026-12-01, relayed by the org orchestrator: "So yeah, I think chart [sic, chat] gating the session and GitHub approval CI is good. Yeah.". | **structural** |
