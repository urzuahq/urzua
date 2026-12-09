---
Stable-Id: 01M9B3S927H2VWXZYVMNDVN2KH
Status: Accepted
Date: 2026-12-08
Accepted-on: 2026-12-08
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
Derives-from: RFC-52
---
# 111 — Folder records, field formats and declared evidence categories are options any record type can declare

## Context

`RFC-52`, accepted by the maintainer on 2026-12-08 (task 1494 on the org status page), proposes
configuration options that let structured prose agents run on, such as agent skills and agent
commands, be declared as ordinary record types without engine code that names either. Three shapes
cannot be declared today:

- **A record that is a folder.** Every record is one file, so a record with files beside it (a skill
  folder holding `SKILL.md` and scripts, an ADR with its diagrams) cannot say they belong to it, and a
  missing or orphaned attachment is never reported.
- **A field with an open but shaped value.** `field_values` checks a closed list only. This one is
  already built: `MILE-381` shipped `field_formats` (`pattern`, `forbid_pattern`, `max_length`, read
  by `field.value-format`; `docs/reference/config.md`, Record types).
- **Evidence other than the built-in categories.** `spec`, `code`, `test` and `record` are fixed in
  code (`rules/embodiment.rs`, `parse_realized_by`), and a locator with any other prefix is dropped
  without a word, so a pinned eval or benchmark result cannot be cited as evidence.

A fourth need, a record's id taken from its file or folder name, is decided separately by `ADR-112`
(`RFC-54`), per decision 1195 (org status page, 2026-12-07): "A: a separate RFC for name-based ids,
then an ADR, then MILE-380".

The real cases are this repository's agent commands (`.claude/commands/` and
`plugins/claude-code/commands/`, four of them in both directories with nothing comparing the copies)
and the public Agent Skills format, whose stated limits (a lowercase hyphenated `name` of at most 64
characters equal to the folder name, a `description` of at most 1024 characters with no XML tags) are
today written by hand in a script per library, the coexistence `SPEC-1` calls failure.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A: general options any record type can declare, with skill and command as `urzua init` profiles | Keeps the engine config-driven (`SPEC-1`, `ADR-101`); the same options serve an ADR corpus with diagrams or a result-evidenced record | Several engine options to build before a skill profile is useful |
| B: skill-specific engine code | Quicker to a first skill check | Hardcodes one format in Rust source, against the founding claim; rejected by decision 1172 |

## Decision

In the context of structured prose that urzua cannot declare today, facing agent skills and commands
that agents edit with no lifecycle, revision log or evidence, we decided option A, accepting
`RFC-52` as proposed:

1. **Folder records with attachments.** A record type may declare `layout: folder` with
   `entry: <file name>`. Each folder under the type's `dir` that holds the entry file is one record,
   read from the entry file; every other file in the folder is an attachment of that record. A body
   reference to an attachment resolves relative to the folder (`MILE-268`'s markdown-link
   citations), a reference to a missing attachment is a finding, an attachment nothing references is
   reported, and a folder under `dir` without the entry file is a finding naming the folder. Folders
   nest as `MILE-254` allows. Omitted, `layout` is `file`, today's behaviour.
2. **Field patterns and lengths** are `field_formats` as `MILE-381` shipped them: per field
   `pattern`, `forbid_pattern` and `max_length`, each element of a list or comma-separated value
   judged, with blank, placeholder and pending values left to `field.quality` and `field.pending`.
3. **Declared evidence categories.** A configuration may declare a further category under
   `embodiment.tiers` (for example `result`), which any record type may then cite in `Realized-by`,
   pinned like any locator. urzua reads the file and never runs it: a pinned result for the record's
   current version counts as that tier's evidence, and the record changing after its result is
   drift. A locator whose prefix no built-in or declared category names is a finding, not dropped
   silently (`SPEC-1`). Decision 1206 (org status page, 2026-12-07): "C: make evidence categories
   declarable under embodiment.tiers now, so any type can declare a result category".
4. **Profiles, not engine code.** `urzua init` gains a `skill` profile and a `command` profile,
   written out as ordinary `record_types` entries like its existing profiles (`SPEC-5`), configuring
   the lifecycle, authority, revision log and evidence every type already has. No code path names a
   skill, a command or another profile. Decision 1172 (org status page, 2026-12-07): "A: a 'skill'
   profile in urzua init, no skill-specific engine code". The profiles' `identity: {from: name}` and
   their field equal to the id come from `ADR-112`.
5. **Dogfood.** This repository declares its agent commands as records. Since `extra_dirs` share one
   id namespace with `dir`, each command copied into the plugin directory becomes a duplicate-id
   finding, so the repository says which copy is the source.
6. **Phase.** Skill linting ships at the front of Phase 1, ahead of `MILE-102`. The maintainer,
   relayed 2026-12-07: "But shouldn't skill linting ship in phase one? ... So we just move it to the
   front of phase one".

Each option is off unless declared, so a configuration that declares none behaves as before
(`ADR-101`, "Opt-in configuration"). Out of scope, as `RFC-52` states: judging what a record says,
running evals or calling a model, and enforcing an agent's tool calls at runtime.

## Reversibility

Moderate. Each option is opt-in, so removing one affects only a configuration that declared it, but
once adopters declare `layout: folder` or a result category, withdrawing it breaks their
configuration and needs a schema migration (`schema_version.rs`). `layout` is not a record-type key
today; the removed `header_layout` key is unrelated and its migration does not touch `layout`.

## Consequences

- `MILE-380` builds the folder layout and attachments; `MILE-405` builds declared evidence
  categories. Neither waits on anything further once this decision is accepted, except `MILE-380`'s
  name-id items, which wait on `ADR-112`.
- An unknown `Realized-by` prefix becomes a finding where it was silently dropped, so a corpus that
  carries one sees a new finding.
- Discovery, `urzua new` and every rule that reads a record path must handle a record whose path is
  a folder's entry file.
- `RFC-52` (decision 451, 2026-12-01, "B: amendment") says that on its acceptance `ADR-101` gets a
  dated amendment naming structured prose that agents run on (skills, commands) as governed records,
  its Decision text unchanged, and that this ADR cites it. That amendment is not yet written; it is
  added in its own change and this record then cites it.
- Structural presence is still not content-scope correctness: a skill whose `description` passes
  every format check can still misdescribe the skill (`SPEC-1`).

## References

- `RFC-52`, the proposal; `ADR-112` and `RFC-54`, name-derived ids.
- `ADR-101` (mission and principles), `SPEC-1` (the founding claim), `SPEC-5` (profiles), `SPEC-3`
  (configuration, authority).
- `MILE-380`, `MILE-381`, `MILE-405`, `MILE-254`, `MILE-268`, `MILE-102`.
- The Agent Skills format: agentskills.io.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Filed `Proposed`. **Why:** `RFC-52` was accepted by the maintainer on the org status page (task 1494, 2026-12-08), and decision 1195 (org status page, 2026-12-07) set the order: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". Acceptance of this record is the maintainer's. | **structural** |
