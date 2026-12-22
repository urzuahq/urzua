---
Stable-Id: 01MA04DN9EDQ6G9AN2N0E54NMG
Status: Open
Found-in: the independent review of pull request 887, 2026-12-16
Realized-by:
Implements:
---
# 296 — The decider gate judges a pull request against whatever base it was opened on, and retargeting it to main does not re-run the check

## What was wrong

The base-branch authority gate judges a pull request with the urzua build, gate script and authority
table of the branch the pull request targets: `authority-base` in `.github/workflows/ci.yml` checks out
`github.base_ref`, and the separate `decider gate` workflow pull request 887 adds checks out
`github.event.pull_request.base.ref`. Neither workflow runs on `edited`, the event GitHub sends when a
pull request's base changes (RFC-1 R2 keeps `edited` out of every trigger, and workflow-lint enforces it).

So a pull request opened against a branch an agent controls is judged by that branch's script and table.
Scenario, reasoned from GitHub's triggers and not reproduced on GitHub: an agent pushes a branch whose
`.urzua/config.yaml` lists the agent as a decider (or whose gate script always passes), opens a pull
request against it that changes a protected path, and the gate goes green on the head commit. It then
retargets the pull request to `main`. No run starts, the green result stays on the head commit, and the
pull request can merge with no maintainer approval. `.urzua/config.yaml` is not in `.github/CODEOWNERS`,
so the code-owner review rule does not catch it either.

## Why nothing caught it

The gate's tests plant a change against this repository's own base; none opens a pull request against a
second branch or changes the base after the run. The design assumed the base is always the default branch.

## References

- `.github/workflows/ci.yml` (`authority-base`, the `ref:` of its base checkout); the `decider gate`
  workflow pull request 887 adds keeps the same behaviour.
- A likely fix: the gate fails unless the pull request's base is the default branch (or a declared
  protected branch), so a retarget cannot carry a green result over. Adding `edited` conflicts with RFC-1 R2.
- Pull request 887, which moves the decider check out of `ci` into its own required check.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-16 | Initial record, filed `Open`. **Why:** found by the independent review of pull request 887; filed at the orchestrator's request. | **structural** |
