---
Stable-Id: 01M8R8JPCD2Q5RYK7E16PQYNND
Status: Draft
Date: 2026-12-01
Author: beauwilliams
Supersedes / Superseded-by:
---
# 52 — Agent skill files are a governed record type

## Summary

Govern agent skill files (a folder holding `SKILL.md` and its attachments) and agent command files as urzua records: declared fields and limits, a lifecycle with a decider, a revision log for every change, and pinned evidence that the skill was tested. It is the same engine and the same configuration; it needs folder identity (`MILE-380`) and field patterns and lengths (`MILE-381`) before it can be declared.

## Motivation

`ADR-101` names urzua the verifiable layer between agent-authored change and the decisions behind it. The instructions agents run on are part of that layer and are themselves changed by agents, with nothing tracking who changed what, why, or whether the change was tested. Three pieces of evidence:

- **This repository.** The agent commands in `.claude/commands/` and `plugins/claude-code/commands/` are frontmatter Markdown that agents edit. Four of them exist twice, identical today, and nothing would report the copies drifting apart. A change to one carries no revision row and no reason.
- **A public format with stated limits.** The Agent Skills format gives each skill a folder named after it, holding `SKILL.md`, whose `name` must equal the folder name, with a lowercase hyphenated `name` of at most 64 characters and a `description` of at most 1024 characters with no XML tags. Those are declarable checks, today written by hand in a script per library.
- **Public precedent for the need.** ratchet (github.com/itsthecsguy/ratchet, MIT) lints `CLAUDE.md`, `AGENTS.md` and `SKILL.md` files (bad frontmatter, dead globs, stale paths, broken links) and turns their rules into hook-enforced checks on agent tool calls. Its lint is per file; nothing in it reads a skill as a record with a lifecycle, relations or evidence.

## Proposal

1. **A skill is a record type.** Declared in configuration like any other: `dir`, folder identity (`MILE-380`), `required_fields` and `known_fields` for its frontmatter, `pattern` and `max_length` (`MILE-381`), `sections` for its body. `urzua init` gains a built-in `skill` profile, as it has `adr`, `rfc` and `spec`.
2. **Change management.** A skill is a living document like a `spec`: edited in place, a substantive change is a `Version` bump and a revision-log row (`revision-log.version-bump-required`, `revision-log.change-class-required`). Its `Status` (for example `Draft`, `Active`, `Deprecated`) follows a declared state machine, and `authority` names who may move it to `Active`, so an agent can draft a skill but not publish it.
3. **Attachments.** Files in a skill's folder belong to it. A body reference to an attachment resolves relative to the folder, a missing one is a finding, and an attachment nothing references is reported.
4. **Evidence.** A skill's evidence field may cite a pinned eval result file. urzua reads the pinned result and never runs the eval, so `Verified` means "a result for this version exists and is pinned", and drift means the skill changed after its result.
5. **Dogfood.** This repository declares its own agent commands as records, which turns the two copies into a finding the moment they differ.

## Open questions

- Is a skill a new built-in type, or only a profile over the general engine? The mission says the engine is general, which argues for a profile.
- Folder identity has no number. Does a slug id need its own RFC before `MILE-380` is built?
- Is a single-file command the same type as a folder skill, or a second type?
- What may an eval result file prove, and at which tier?
- Does `ADR-101`'s mission need an amendment to name agent instructions, or does "the decisions behind it" already cover them? Answered by the maintainer on 2026-12-01 (decision 451, "B: amendment"): when this RFC is accepted, `ADR-101` gets a dated amendment naming the instructions agents run on (skills, commands) as governed records, its Decision text unchanged, and the ADR accepting this RFC cites the amendment.
- Where does this sit against `MILE-102`, which is the Phase 1 priority?

## Non-goals

- Judging what a skill says. Structural presence is not content-scope correctness (`SPEC-1`).
- Running evals, or calling a model.
- Enforcing an agent's tool calls at runtime. That is what a hook-rule tool like ratchet does; urzua's harness guards record edits only.

## References

- `ADR-101`, the mission and principles.
- `MILE-254` (nested record directories), `MILE-380` (folder identity), `MILE-381` (field patterns and lengths), `MILE-268` (markdown-link citations), `MILE-102` (replace a hand-written linter).
- The Agent Skills format: agentskills.io.
- ratchet: github.com/itsthecsguy/ratchet.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Draft`. **Why:** the maintainer asked on 2026-12-01 to "expand the urzua vision to also skill change management and validation as a record candidate". | **structural** |
> | 2026-12-01 | Recorded the maintainer's answer to the `ADR-101` question (decision 451, 2026-12-01: "B: amendment"); `Status` unchanged. | **structural** |
