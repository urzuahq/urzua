---
Stable-Id: 01M98D7EKF7JNZMKPK8BHGH0N1
Status: Planned
Phase: '1'
Track: schema-governance
Implements: RFC-52
Depends-on: MILE-380, MILE-381, RFC-54
Blocked-on: —
---
# 402 — urzua init ships skill and command profiles, and this repository declares its own commands

## What

Add `skill` and `command` to `urzua init`'s built-in profiles (`SPEC-5`), each written out as an ordinary `record_types` entry built from `RFC-52`'s folder layout and field patterns and `RFC-54`'s name ids, with no engine code that names either. Declare this repository's own agent commands as records with the `command` profile.

## Why

Decision 1172 (org status page, 2026-12-07): "A: a 'skill' profile in urzua init, no skill-specific engine code". The maintainer put skill linting at the front of Phase 1, relayed by central on 2026-12-07: "But shouldn't skill linting ship in phase one? ... So we just move it to the front of phase one". This repository's commands under `.claude/commands/` and `plugins/claude-code/commands/` are edited by agents with no revision row, and four (`amend`, `done`, `repin`, `reverify`) exist in both directories with nothing comparing them (`RFC-52`, Dogfood).

## Done means

- `urzua init --types skill` writes a `skill` record type with `layout: folder`, `entry: SKILL.md`, `identity: {from: name}`, required `name` and `description`, `name` matching `^[a-z0-9]+(-[a-z0-9]+)*$` with at most 64 characters and equal to the id, and `description` of at most 1024 characters with no XML tag; an integration test reads the written `.urzua/config.yaml`.
- `urzua init --types command` writes a `command` record type with `layout: file`, `identity: {from: name}` and a required `description`; an integration test reads the written `.urzua/config.yaml`.
- `urzua check` on a fixture skill corpus reports a `name` over 64 characters, a `name` that differs from its folder, a `description` holding an XML tag, a folder without `SKILL.md`, and a missing referenced attachment, each as a finding, and passes a valid skill.
- The fixture test above passes unchanged with the type renamed (for example to `agent-skill`), showing that no engine code branches on a type named `skill` or `command`; both exist only as profile data.
- `SPEC-5`'s profile table lists `skill` and `command`, with their required fields and lifecycle.
- The `skill` and `command` profile documentation tells agents to always pass `--name` to `urzua new`, deriving a name from the title being a convenience for people (`RFC-54`).
- This repository's `.urzua/config.yaml` declares `.claude/commands/` and `plugins/claude-code/commands/` as one `command` type, and `urzua check docs/` (or the configured scope) examines every command file, shown by the report's population.
- The commands copied into both directories are reported as duplicate ids, and each is resolved (one copy made the source, or the copy removed or waived with a reason) so this repository's own check stays at zero standing warnings.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`. **Why:** `RFC-52`'s profiles and Dogfood section, asked for by central on 2026-12-07; decision 1172 (org status page, 2026-12-07): "A: a 'skill' profile in urzua init, no skill-specific engine code"; decision 1195 (same day) puts name ids in `RFC-54`, so this waits on it. | **structural** |
> | 2026-12-07 | Done means gains the profile-documentation item telling agents to pass `--name` (`RFC-54`). `Status` unchanged. **Why:** the maintainer, relayed by central on 2026-12-07: "happy with added 2 safeguards". | **structural** |
> | 2026-12-09 | Items 1 to 6 of Done means are delivered by this change: the `skill` and `command` profiles, their integration tests, the fixture skill corpus test (also under a renamed type), `SPEC-5`'s table and the `--name` instruction. Items 7 and 8, this repository's own `.urzua/config.yaml` and the duplicate commands, remain; no `Realized-by` locator is set and `Status` is unchanged. **Why:** a partial delivery is recorded without evidence of the whole. | **structural** |
