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

The maintainer decided on 2026-12-21 (decision 4455) that "we don't use GitHub issues": work in an
urzuahq repository is tracked as urzua records (a milestone, a bug, a task, or an item on an existing
milestone). Agents had filed about 27 GitHub issues across the org, because no repository rule said
otherwise. On 2026-12-21 the open issues that were not from bots numbered 14 in podio, 9 in garita, 1
in decision-agent-kit and 1 in urzua (#280, moved to `BUG-301` in pull request 902). The maintainer
asked for the rule to be delivered in each repository's own instructions, not in the podio
orchestration kit, and to be recorded as a decision in the repository.

What exists today:

- This repository's `AGENTS.md` already says "track work as a `milestone` or `bug` through `urzua new`,
  not notes". It never names GitHub issues, so an agent did not read it as covering them.
- The block that `urzua harness install` writes into the instructions file comes from
  `rust/crates/urzua-cli/bundle/instructions.md`. It already says "Write records with their drafting
  commands and `urzua new`". That bundle ships to every adopter, and it is part of the harness, which
  `ADR-109` freezes (fixes only) until `MILE-395` moves it to agent-harness-kit.
- Only urzua (`harness.instructions_file: AGENTS.md`) writes that block. decision-agent-kit declares the
  claude-code adapter but its `AGENTS.md` has no harness block. podio, garita, platform and agent-cli-kit
  have an urzua configuration but no `AGENTS.md`. ui-kit has an `AGENTS.md` and no urzua configuration.
- decision-agent-kit runs Renovate, whose Dependency Dashboard is a GitHub issue. Decision 4455 leaves
  bot issues alone.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. urzua's harness bundle tells every adopter to track work as records, not issues | One place; every repository with the harness block gets it | Imposes one organisation's practice on every adopter, though an adopter may rightly track work in issues or elsewhere; changes the harness bundle, which `ADR-109` freezes; reaches only repositories that write the block, which today is urzua alone |
| B. A configured line in the harness: a repository declares its tracking rule in `.urzua/config.yaml`, and the instructions block states it | Config-driven, not hardcoded; one declaration per repository | A new harness feature, so it is kit work under `MILE-395`, not something urzua can build now; still reaches only repositories that write the block |
| C. Each repository states the rule in its own agent instructions, citing this decision (recommended) | Works now, under the freeze; each repository owns its rule and its wording; covers repositories without the harness block; an adopter is not bound by urzuahq's practice | Six files to change and keep in step; a rule in prose binds no tool |
| D. Turn GitHub Issues off in each repository's settings | Enforces it: nothing can be filed | A host setting, so the maintainer's act; switching issues off stops Renovate's Dependency Dashboard where Renovate runs; hides the existing issues instead of moving them |

## Decision

Recommended, for the maintainer to decide: in the context of urzuahq's repositories, which dogfood
urzua, facing agents that filed GitHub issues because no rule said not to, option C: each urzuahq
repository states in its own agent instructions that work is tracked as urzua records and never as
GitHub issues, that a follow-up goes into a record (a new one, or an item on an existing milestone),
that an agent files no GitHub issue, and that bot issues such as Renovate's Dependency Dashboard are
left alone. Each repository cites this record. The aim is that an agent working in any urzuahq
repository sees the rule where it reads its instructions, accepting that the rule is prose in six
places with no tool enforcing it.

Option B is recorded as kit work for agent-harness-kit, held on `MILE-395`, so a later harness can carry
the rule as configuration. Option D is left to the maintainer for each repository, after its open
issues are moved; it does not fit a repository that runs Renovate.

## Reversibility

Easy. It is prose in each repository's instructions, and removing it is one edit in each. Nothing in
urzua's engine or harness changes. If it proves wrong, the cost is the issues an agent did not file.

## Consequences

- This repository's `AGENTS.md`, under "The record-type workflow", says GitHub issues are not used and
  a follow-up goes into a record. Its rules section in `docs/reference/agent-rules.md` gives the reason.
  `SPEC-19` gets a revision row, as for any substantive edit to `AGENTS.md`.
- Each other urzuahq repository makes the same statement in its own instructions file. podio, garita,
  platform and agent-cli-kit have none, so each first needs a minimal `AGENTS.md` (or adds the line to
  the instructions file its agents already read).
- `/bug` and `/milestone` stay the way to file. No new record type or command is needed.
- Nothing stops an agent from filing an issue, short of option D. A filed issue is found by a person
  or a sweep, as decision 4455's sweep found these.
- urzua's own adopters are unaffected: urzua's bundle and product behaviour do not change.

## References

- Decision 4455 (the maintainer, relayed by the org orchestrator on 2026-12-21).
- `ADR-109`: the harness freeze; `MILE-395`: the move to agent-harness-kit.
- `SPEC-19`: this repository's agent guardrails, which govern `AGENTS.md`.
- `RFC-52`: skill files as records; the drafting skills (`/bug`, `/milestone`) are the filing route.
- `BUG-301`: issue 280, moved into a record under decision 4455.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-21 | Filed `Proposed`, with options A to D and a recommendation (C). **Why:** the org orchestrator relayed the maintainer's decision 4455 on 2026-12-21, which says urzuahq tracks work as urzua records and never GitHub issues, and asked for a decision record in the repository and a mechanism delivered through each repository's instructions. The choice among the options is the maintainer's. | **structural** |
