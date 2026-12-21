---
Stable-Id: 01MACWH13EPV6F25GWGPS1QA55
Status: Proposed
Date: 2026-12-21
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
---
# 116 — Work in urzuahq repositories is tracked as urzua records, and each repository states the rule in its own agent instructions

## Context

The maintainer decided on 2026-12-21 (decision 4455) that urzuahq does not use GitHub issues: work is
tracked as urzua records. Agents had filed about 27 issues across the org, because no repository rule
said otherwise. This repository's `AGENTS.md` says to track work as a `milestone` or `bug`, but never
names GitHub issues. The maintainer asked for a plain rule in each repository's instructions, not in
the podio orchestration kit, which stays generic.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. One line in each urzuahq repository's `AGENTS.md` (chosen) | Plain; works now; each repository owns it | Prose in seven places; nothing enforces it |
| B. urzua's harness bundle or adopter template ships the line | Reaches every adopter | It is urzuahq's practice, not urzua's: an adopter may rightly take reports through issues; the bundle is harness code, frozen by `ADR-109` |
| C. Turn GitHub Issues off per repository | Enforced | A host setting, the maintainer's per repository; stops Renovate's Dependency Dashboard where Renovate runs |

## Decision

In the context of urzuahq's repositories, facing agents that filed GitHub issues because no rule said
not to, we decided that each urzuahq repository's `AGENTS.md` carries this text, citing this record:
"This repository dogfoods urzua: plans, decisions, milestones, bugs and tasks are urzua records
(`urzua new`, `urzua check`). Track all work there; never open a GitHub issue. Leave bot issues, such as
Renovate's Dependency Dashboard, alone." The aim is that an agent sees the rule where
it reads its instructions, accepting that nothing enforces it. A repository without an `AGENTS.md`
creates one with the line. Option B stays out of urzua's product; a later harness may offer it as
configuration (agent-harness-kit, held on `MILE-395`).

## Reversibility

Easy: one line per repository.

## Consequences

- This repository's `AGENTS.md` gains the line under "The record-type workflow", with a `SPEC-19` revision
  row.
- podio, garita, platform and agent-cli-kit have no `AGENTS.md` and create one; decision-agent-kit and
  ui-kit add the line to theirs. ui-kit has no urzua configuration, so it adopts urzua or points to where
  its work is tracked.
- An issue an agent still files is found by a person or a sweep.

## References

- Decision 4455 (the maintainer, relayed by the org orchestrator on 2026-12-21).
- `ADR-109` and `MILE-395`: the harness freeze and the move to agent-harness-kit.
- `SPEC-19`: this repository's agent guardrails, which govern `AGENTS.md`.
- `BUG-301`: the issue (280) this repository moved into a record under decision 4455.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-21 | Filed `Proposed`, with options A to D and a recommendation (C). **Why:** the org orchestrator relayed the maintainer's decision 4455 on 2026-12-21, which says urzuahq tracks work as urzua records and never GitHub issues, and asked for a decision record in the repository and a mechanism delivered through each repository's instructions. The choice among the options is the maintainer's. | **structural** |
> | 2026-12-21 | Narrowed to one `AGENTS.md` line per repository, with the line's text, and three options. Option B (urzua ships the line to adopters) is kept out of urzua's product. **Why:** the org orchestrator relayed the maintainer's narrowing on 2026-12-21 (decision 4460): "a plain AGENTS.md rule in each repo ... Keep the ADR small". | **structural** |
> | 2026-12-21 | The per-repository text now says the repository dogfoods urzua and lists what is a record (plans, decisions, milestones, bugs, tasks). **Why:** the maintainer asked for it, relayed by the org orchestrator on 2026-12-21 (decision 4461): "include a dogfooding instruction in the same AGENTS.md text". | **structural** |
