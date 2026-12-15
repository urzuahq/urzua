---
Stable-Id: 01M9E4YS1J5BH4QKQA1CRJFR05
Status: Accepted
Date: 2026-12-09
Accepted-on: 2026-12-09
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

The contract is changing. Its RFC-9 (Draft, contract version 1.3) lets a tool declare, in `describe`,
`cannot_run: block` or `cannot_run: report` for each exempt hook command. The default is `block`, and
the value is fixed for a release, so it is a declared, versioned posture and not a runtime switch.

What the hooks do today (`ADR-89` section 4 and its amendments, `docs/reference/agent-harness.md`):
`editor-hook` is `on_unjudged: allow`, while `acceptance` and `protected-paths` are `on_unjudged: deny`.
Every protected path (about thirty, `AGENTS.md`) is refused at write time through the edit tools.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. Keep `ADR-107` and `ADR-89` as they are | Nothing to build; contract 1.1 conformance stays reachable | Contradicts accepted `RFC-56`; an ordinary edit is refused when urzua cannot run, although undoing it is one commit |
| B. Adopt all three re-weighings now, and declare `cannot_run: report` under the contract's RFC-9 (chosen) | Matches `RFC-56`; CI's merge gate stays the guarantee (`ADR-71`); an agent is not stopped by a missing binary; the posture is declared to every caller in `describe` | urzua conforms to the contract only from version 1.3, so `MILE-369` and `MILE-370` move from 1.1 to 1.3 and wait on RFC-9's acceptance |
| C. Adopt only the `ADR-89` changes; keep `ADR-107`'s blocking hooks | Conformance kept | Half of `RFC-56`; the git and editor hooks still refuse on a missing binary |

## Decision

In the context of accepted `RFC-56` and decision 2188, facing guardrails that refuse ordinary,
cheaply undone acts at write time, we decided to size each refusal by `RFC-56`'s rule, to keep a
person's attention on what is costly or silencing, accepting that urzua conforms to the agent CLI
contract only from version 1.3, whose RFC-9 lets a tool declare a report-only hook.

Specifically:

1. **A hook that cannot run urzua reports, and does not block** (amends `ADR-107` items 1 and 3). A git
   hook or the editor hook that cannot get a verdict (the binary missing, unable to start, dying without
   a report, or answering `not-run`) prints the contract's `not-run` report and lets the action happen.
   CI's merge gate still fails closed, so nothing reaches the default branch unjudged (`ADR-71`).
   urzua declares `cannot_run: report` for each exempt hook command in `describe`, as the contract's
   RFC-9 allows. `ADR-107` item 2 (no `hooks.on_not_run` key) stands: the posture is fixed for a
   release and declared, not switched.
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
5. **The contract.** urzua conforms to agent CLI contract version 1.3, whose RFC-9 allows the
   declaration in item 1, and does not claim an earlier version. Until RFC-9 is accepted, urzua claims
   no new contract version.

## Amendment (2026-12-15): `protected-paths` keeps `on_unjudged: deny` by default; a repository may set `allow`

Item 2 says `protected-paths` changes to `on_unjudged: allow`, and the Context reads that as the default
becoming report-and-allow for edits. The engine's default never changed: `protected-paths` defaults to
`on_unjudged: deny` in the engine, in the hook's fallback for an edit the engine gave no verdict on, and in
`SPEC-3`. Only this repository's own `.urzua/config.yaml` sets `on_unjudged: allow` (`BUG-289`).

The maintainer chose to keep that default (decision 3778, answer a; the user in chat, 2026-12-15: "Fine, let's default a deny, and then you can override that in the config."). So item 2 is read as:
`protected-paths` defaults to `on_unjudged: deny`, so an agent's edit urzua could not judge is refused; a
repository may set `on_unjudged: allow` in its configuration to let that edit through with a report, as
this repository does. `acceptance` is unchanged at `on_unjudged: deny`. Items 1, 3, 4 and 5 are unchanged:
a hook that cannot run urzua at all still reports and lets the action happen (item 1), because nothing can
read `on_unjudged` without the binary.

## Amendment (2026-12-15, superseding the one above): the engine follows item 2; `protected-paths` defaults to `on_unjudged: allow`

Item 2 says `protected-paths` changes to `on_unjudged: allow`. The engine never followed it: its default,
the hook's fallback for an edit the engine gave no verdict on, and `SPEC-3` all kept `deny`, and only this
repository's own `.urzua/config.yaml` set `allow` (`BUG-289`). The engine is brought in line with item 2:
`protected-paths` with no `on_unjudged` lets an agent's edit urzua could not judge through with a report.

The principle, decision 3813 (the maintainer in chat, 2026-12-15: "Yeah, I think we should have permissive by default, and they can opt in for more strictness."),
which supersedes decision 3778 and the amendment above: permissive by default in the agent loop, strict at the merge gate, where
CI fails closed; a repository opts in to strictness in the loop by setting `on_unjudged: deny` under
`harness.guardrails.protected-paths`. `acceptance` is unchanged at `on_unjudged: deny`. Items 1, 3, 4 and 5
are unchanged.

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
- `MILE-369` and `MILE-370` (contract conformance and 1.1) move to contract 1.3 and wait on RFC-9's
  acceptance (item 5). Their items that assume a blocking hook are waived, citing this ADR, once it is
  `Accepted`.
- `.urzua/config.yaml` (`on_unjudged` for `protected-paths`, the narrowed path list) and the
  `.git-hooks` scripts change. Both are protected paths, so they go to the maintainer as Apply cards.
- `docs/reference/agent-harness.md`, `docs/reference/ci.md`, `SPEC-19` and `AGENTS.md`'s accepted-risk
  list are rewritten to say what is refused and what is only reported.

## References

- `RFC-56` (accepted), and its answers in decisions 2128, 2129 and 2130.
- `ADR-107`, `ADR-89` (section 4 and its amendments), `ADR-71`.
- `MILE-368`, `MILE-369`, `MILE-370`, `MILE-277`, `MILE-216`, `MILE-389`, `COND-0009`.
- Decision 2188 (org status page, 2026-12-09).
- The agent CLI contract's RFC-4 section 5.1, and its RFC-9 (Draft, contract version 1.3).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Proposed`. **Why:** decision 2188 (org status page, 2026-12-09), the maintainer's answer: "a: close #754; draft an ADR deciding RFC-56 (amends ADR-107, ADR-89)". Acceptance is the maintainer's. | **structural** |
> | 2026-12-09 | Cites the contract's RFC-9 (Draft, contract 1.3): item 1 declares `cannot_run: report` in `describe`, item 5 targets contract 1.3, and `MILE-369`/`MILE-370` move to 1.3. Still `Proposed`. **Why:** central's relay of 2026-12-09: "RFC-9 Draft is up ... Go ahead: edit ADR-114 to cite it, re-scope MILE-369/370, and file the Accept card with RFC-9 linked." | **substantive** |
> | 2026-12-15 | Added the amendment of 2026-12-15: `protected-paths` keeps `on_unjudged: deny` by default, and a repository may set `allow`. Decision text unchanged. **Why:** `BUG-289` found item 2's default never reached the engine; decision 3778, answer a ("Fine, let's default a deny, and then you can override that in the config."), keeps the default deny. | **substantive** |
> | 2026-12-15 | Added a second amendment of 2026-12-15, superseding the first: the engine follows item 2, so `protected-paths` defaults to `on_unjudged: allow` and a repository opts in to `deny`. Decision text unchanged. **Why:** `BUG-289` found item 2's default never reached the engine; decision 3813 ("Yeah, I think we should have permissive by default, and they can opt in for more strictness."), superseding decision 3778, sets permissive in the agent loop and strict at the merge gate. | **substantive** |
