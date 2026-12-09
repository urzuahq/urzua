---
Stable-Id: 01M9E4YS1J5BH4QKQA1CRJFR05
Status: Proposed
Date: 2026-12-09
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
---
# 114 — Guardrails are sized by risk: a hook that cannot run urzua reports, and the edit-time refusal narrows

## Context

`RFC-56` is `Accepted`. It sizes each guardrail by the damage the act would do and the time to notice
and undo it. A refusal at write time is kept only where undoing the act is expensive or impossible,
where the act decides something on a person's behalf, or where the act disables the means of noticing
it. Every other act is reported where the person will see it and reverted by an ordinary commit. Its
Proposal names three re-weighings, each "a later ADR amendment for the maintainer to accept or reject":

- `ADR-107`: a hook that cannot run reports that it did not run, in place of blocking; CI's merge gate
  still fails closed.
- `ADR-89` `on_unjudged`: the default becomes report-and-allow for edits, and stays deny for a move to a
  gated status.
- `ADR-89` section 4: the edit-time refusal narrows to the paths under the sizing rule (the gate's own
  workflow and configuration, the override log, the harness lock); the other protected paths are
  reported, and `diff.decider-required` still holds the merge.

The maintainer chose to decide these in one ADR and to close the pull request that built `ADR-107`'s
fail-closed hooks: decision 2188 (org status page, 2026-12-09), "a: close #754; draft an ADR deciding
RFC-56 (amends ADR-107, ADR-89)".

`ADR-107` was not an internal choice. It conforms urzua to the published agent CLI contract's RFC-4
section 5.1, which says a hook that cannot get a verdict from its tool blocks and that "Nothing turns
this off". Passing that contract's runner and printing contract version 1.1 depend on it (`MILE-369`,
`MILE-370`). Reversing `ADR-107` therefore costs conformance unless the contract changes too.

What the hooks do today (`ADR-89` section 4 and its amendments, `docs/reference/agent-harness.md`):
`editor-hook` is `on_unjudged: allow`, while `acceptance` and `protected-paths` are `on_unjudged: deny`.
Every protected path (about thirty, `AGENTS.md`) is refused at write time through the edit tools.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. Keep `ADR-107` and `ADR-89` as they are | Nothing to build; contract 1.1 conformance stays reachable | Contradicts accepted `RFC-56`; an ordinary edit is refused when urzua cannot run, although undoing it is one commit |
| B. Adopt all three re-weighings now, and ask the contract to allow a report-only hook for a tool that cannot run (chosen) | Matches `RFC-56`; CI's merge gate stays the guarantee (`ADR-71`); an agent is not stopped by a missing binary | urzua stops conforming to contract RFC-4 section 5.1 until the contract changes; `MILE-369` and `MILE-370` wait on that |
| C. Adopt only the `ADR-89` changes; keep `ADR-107`'s blocking hooks | Conformance kept | Half of `RFC-56`; the git and editor hooks still refuse on a missing binary |

## Decision

In the context of accepted `RFC-56` and decision 2188, facing guardrails that refuse ordinary,
cheaply undone acts at write time, we decided to size each refusal by `RFC-56`'s rule, to keep a
person's attention on what is costly or silencing, accepting that urzua does not conform to the agent
CLI contract's RFC-4 section 5.1 until that contract allows a report-only hook.

Specifically:

1. **A hook that cannot run urzua reports, and does not block** (amends `ADR-107` items 1 and 3). A git
   hook or the editor hook that cannot get a verdict (the binary missing, unable to start, dying without
   a report, or answering `not-run`) prints the contract's `not-run` report and lets the action happen.
   CI's merge gate still fails closed, so nothing reaches the default branch unjudged (`ADR-71`).
   `ADR-107` item 2 (no `hooks.on_not_run` key) stands: there is still no switch, only a different
   fixed behaviour.
2. **`on_unjudged` defaults to allow for edits, and to deny for a gated status move** (amends `ADR-89`).
   `protected-paths` changes to `on_unjudged: allow` with a report; `acceptance` stays `on_unjudged:
   deny`, since a gated status move decides something on a person's behalf.
3. **The edit-time protected-path refusal narrows** (amends `ADR-89` section 4) to the paths that
   disable the means of noticing: the gate's own workflows and configuration (`.github`,
   `.urzua/config.yaml`), the override log and the harness lock and cache. Every other protected path is
   reported after the edit by the post-command check and `check`, and `diff.decider-required` still
   requires the maintainer before it merges.
4. **More lockdown waits on evidence.** `MILE-277`, `MILE-216` and `MILE-389` wait on `COND-0009`, as
   `RFC-56` says.
5. **The contract.** urzua asks the agent CLI contract to allow a hook that cannot run its tool to
   report instead of blocking. Until it does, urzua does not claim contract version 1.1.

## Reversibility

Moderate. Each item is a default or a path list, so walking one back is a new amendment and a small code
change. The real cost if this is wrong is an agent's change that lands on a branch unrefused. `RFC-56`
accepts that, because it is reported at once and the merge gate still holds it. `COND-0009` records the
case that would show it was wrong.

## Consequences

- `ADR-107` and `ADR-89` each get a dated amendment pointing here once this is `Accepted` (the
  maintainer's act). Their decision text stays.
- `MILE-368` (fail-closed hooks) no longer describes the direction; its remaining items need the
  maintainer's call (waive or close). #754, which built them, is closed by decision 2188.
- `MILE-369` and `MILE-370` (contract conformance and 1.1) wait on the contract change in item 5.
- `.urzua/config.yaml` (`on_unjudged` for `protected-paths`, the narrowed path list) and the
  `.git-hooks` scripts change. Both are protected paths, so they go to the maintainer as Apply cards.
- `docs/reference/agent-harness.md`, `docs/reference/ci.md`, `SPEC-19` and `AGENTS.md`'s accepted-risk
  list are rewritten to say what is refused and what is only reported.

## References

- `RFC-56` (accepted), and its answers in decisions 2128, 2129 and 2130.
- `ADR-107`, `ADR-89` (section 4 and its amendments), `ADR-71`.
- `MILE-368`, `MILE-369`, `MILE-370`, `MILE-277`, `MILE-216`, `MILE-389`, `COND-0009`.
- Decision 2188 (org status page, 2026-12-09).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Proposed`. **Why:** decision 2188 (org status page, 2026-12-09), the maintainer's answer: "a: close #754; draft an ADR deciding RFC-56 (amends ADR-107, ADR-89)". Acceptance is the maintainer's. | **structural** |
