---
Stable-Id: 01M8R8JPCD2Q5RYK7E16PQYNND
Status: Accepted
Date: 2026-12-01
Accepted-on: 2026-12-08
Author: beauwilliams
Supersedes / Superseded-by:
Deciders: beauwilliams
---
# 52 — Folder records and field patterns for any record type

## Summary

Three configuration options, each usable by any record type: a record can be a folder (an entry file plus the files beside it), a field can declare `pattern`, `forbid_pattern` and `max_length` (`field_formats`, already built by `MILE-381`), and a configuration can declare further evidence categories, such as a pinned eval or benchmark result, that any record may cite. A third need, a record's id taken from its file or folder name instead of a number, is proposed separately in `RFC-54`. With these, agent skills, agent commands and other structured prose can be declared as ordinary record types and shipped as `urzua init` profiles. The engine gains no code specific to any of them. Lifecycle, authority, revision log and evidence already exist for every type; a profile configures them.

## Motivation

urzua is a general engine for structured prose: record types are declared in configuration and the engine validates against the declaration (`ADR-101`, "Records are data, not prose"). Three shapes of record cannot be declared today, whatever the content:

- **A record that is a folder.** Every record is one file. A record that carries attachments (a skill folder with `SKILL.md` and scripts beside it, an ADR with its diagrams) has no way to say the other files belong to it, so a missing or orphaned attachment is never reported.
- **A record named, not numbered.** `identity` reads a file name, and its pattern must capture a `prefix` and a `number` (`docs/reference/config.md`, Record types; `ADR-36` fixed `TYPE-N-slug.md` as the default). A corpus whose files are named by a slug, with no number, cannot be read at all.
- **A field with an open but shaped value.** `field_values` checks a value against a closed list and nothing else. A kebab-case name, a summary with a length limit, or a value that must carry no markup needs a script beside urzua, which is the coexistence `SPEC-1` calls failure.

Two real cases need all three; this RFC covers the first and third, and `RFC-54` the second:

- **This repository.** The agent commands in `.claude/commands/` and `plugins/claude-code/commands/` are frontmatter Markdown named by a slug, and agents edit them. Four (`amend`, `done`, `repin`, `reverify`) exist in both directories, identical today, and nothing would report them drifting apart. A change to one carries no revision row and no reason.
- **A public format with stated limits.** The Agent Skills format gives each skill a folder named after it, holding `SKILL.md`, whose `name` must equal the folder name, with a lowercase hyphenated `name` of at most 64 characters and a `description` of at most 1024 characters with no XML tags. Those are declarable checks, today written by hand in a script per library.

Public precedent: an open-source linter for agent instruction files lints `CLAUDE.md`, `AGENTS.md` and `SKILL.md` files per file. Nothing in it reads such a file as a record with a lifecycle, relations or evidence.

## Proposal

### The options

Each is a key on a record type, off unless declared, so a configuration that does not declare it behaves as before (`ADR-101`, "Opt-in configuration").

1. **Folder records with attachments** (`layout: folder`, `entry: <file name>`). Each folder under the type's `dir` that holds the entry file is one record; the entry file holds the header and body. Every other file in the folder is an attachment of that record. A body reference to an attachment resolves relative to the folder (the markdown-link citations of `MILE-268`), a reference to a missing attachment is a finding, and an attachment nothing references is reported. A folder under `dir` without the entry file is a finding naming the folder. The default, `layout: file`, is today's behaviour. Folders nest as `MILE-254` allows directories to.
2. **Name-derived ids** are proposed in `RFC-54`, not here. Decision 1195 (org status page, 2026-12-07), the maintainer's answer: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". The profiles below use them, so the `identity: {from: name}` lines in the sketch depend on `RFC-54` and the ADR that decides it.
3. **Field patterns and lengths**, built by `MILE-381` as `field_formats` (`docs/reference/config.md`, Record types). Per declared field, `pattern` (must match), `forbid_pattern` (must not match) and `max_length`, read by `field.value-format`. Each element of a list or comma-separated value is judged; blank, placeholder and pending values stay with `field.quality` and `field.pending`. The profiles below use it as shipped.
4. **Declared evidence categories** (`embodiment.tiers`). Evidence categories are fixed in code today (`spec`, `code`, `test`, `record`; `rules/embodiment.rs`, `parse_realized_by`), and a locator with any other prefix is dropped. A configuration can declare a further category under `embodiment.tiers`, for example `result` for a pinned eval run or benchmark output, and any type may then cite it in `Realized-by`, pinned like any locator. urzua reads the file and never runs it: a pinned result for the record's current version counts as that tier's evidence, and the record changing after its result is drift. A locator whose prefix no category declares is a finding, not dropped silently (`SPEC-1`).

`layout` is not a record-type key today. The removed `header_layout` key is unrelated, and the schema migration that drops it (`schema_version.rs`) does not touch `layout`.

### What already exists for every type

A profile configures these; none is added by this RFC.

- **Lifecycle.** `statuses` with `values`, `initial`, `transitions`, `require` and `forbid`, checked by `status.undeclared-value` and `status.transition-allowed` (`SPEC-3`; `SPEC-17` shows the `rfc` declaration).
- **Authority.** `authority.gates` names, per type and target status, the decider group that may make the move, enforced in CI by `diff.decider-required` and in the agent harness (`ADR-89` section 4, `SPEC-3` "Who may accept a record"). A gate on a skill type's `Active` lets an agent draft a skill but not publish it.
- **Revision log.** `revision_log` per type, with `version_bump` naming the field a substantive row must change (`ADR-14`; `revision-log.version-bump-required`).
- **Evidence.** `Realized-by` with pinned locators; a record's status follows its evidence, and drift is detected when pinned code changes (`ADR-84`, `ADR-96`; `ADR-101`, "Nothing is `Done` without evidence").
- **Profiles.** `urzua init` writes a built-in profile out as an ordinary `record_types` entry, and nothing in the configuration names the profile afterwards (`SPEC-5`). Its built-in profiles today are `adr`, `rfc`, `spec` and `prd`.

### Two profiles, sketched

`urzua init` gains a `skill` profile and a `command` profile, written out as configuration like the others:

```yaml
record_types:
  skill:
    dir: .claude/skills
    layout: folder
    entry: SKILL.md
    identity: {from: name}          # depends on RFC-54
    header_shape: yaml-frontmatter
    required_fields: [name, description]
    field_formats:
      name: {pattern: '^[a-z0-9]+(-[a-z0-9]+)*$', max_length: 64}
      description: {max_length: 1024, forbid_pattern: '<[^>]+>'}
    # `name` must also equal the folder name: RFC-54's field equal to the id
    revision_log: {marker: "**Revision log**", required: false}
  command:
    dir: .claude/commands
    extra_dirs: [plugins/claude-code/commands]
    layout: file
    identity: {from: name}          # depends on RFC-54
    header_shape: yaml-frontmatter
    required_fields: [description]
    known_fields: [argument-hint]
    field_formats:
      description: {max_length: 1024, forbid_pattern: '<[^>]+>'}
```

A repository that wants a skill lifecycle adds `statuses` and an `authority` gate to the written-out entry; the profile does not require one, since a host format may not accept extra frontmatter fields. The same options serve any type: an ADR corpus can declare `layout: folder` with `entry: README.md` to keep each decision's diagrams beside it, or `identity: {from: name}` if it names decisions by slug.

### Dogfood

This repository declares its agent commands as records. Because `extra_dirs` share one id namespace with `dir`, each command copied into the plugin directory becomes a duplicate-id finding, which makes the repository say which copy is the source instead of leaving two files to drift.

### Decided

- **Profile, not engine code.** Decision 1172 (org status page, 2026-12-07), the maintainer's answer: "A: a 'skill' profile in urzua init, no skill-specific engine code".
- **The three general options.** The maintainer, relayed by central on 2026-12-07, agreeing that the engine gains `layout: folder` and an id taken from the file or folder name as options any type can use, with `MILE-381` adding field patterns and lengths, so that skill and command are pure configuration: "yep agree".
- **Name ids get their own RFC.** Decision 1195 (org status page, 2026-12-07): "A: a separate RFC for name-based ids, then an ADR, then MILE-380". They are proposed in `RFC-54`, with the id grammar as its open question.
- **Phase.** Skill linting ships at the front of Phase 1, ahead of `MILE-102`. The maintainer, relayed 2026-12-07: "But shouldn't skill linting ship in phase one? ... So we just move it to the front of phase one".
- **`ADR-101`.** Decision 451 (2026-12-01), "B: amendment": when this RFC is accepted, `ADR-101` gets a dated amendment naming structured prose that agents run on (skills, commands) as governed records, its Decision text unchanged, and the ADR accepting this RFC cites the amendment.

- **Declared evidence categories, now.** Option 4 is part of this RFC, not deferred until a result file exists. Decision 1206 (org status page, 2026-12-07), the maintainer's answer: "C: make evidence categories declarable under embodiment.tiers now, so any type can declare a result category".

## Open questions

None. Every question this RFC raised has a recorded answer above.

## Non-goals

- Judging what a record says. Structural presence is not content-scope correctness (`SPEC-1`).
- Running evals, or calling a model.
- Enforcing an agent's tool calls at runtime. urzua's harness guards record edits only.
- Any code path that names a skill, a command or another profile.

## References

- `ADR-101`, the mission and principles; `SPEC-1`, the founding claim.
- `ADR-14` (revision log), `ADR-36` (filename ids), `ADR-84` and `ADR-96` (evidence), `ADR-89` and `SPEC-3` (authority), `SPEC-5` (profiles), `SPEC-17` (the `rfc` schema).
- `MILE-254` (nested record directories), `MILE-380` (folder records and name ids), `RFC-54` (name-derived ids), `MILE-381` (field patterns and lengths), `MILE-405` (declared evidence categories), `MILE-268` (markdown-link citations), `MILE-102` (replace a hand-written linter).
- The Agent Skills format: agentskills.io.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Draft`. **Why:** the maintainer asked on 2026-12-01 to "expand the urzua vision to also skill change management and validation as a record candidate". | **structural** |
> | 2026-12-01 | Recorded the maintainer's answer to the `ADR-101` question (decision 451, 2026-12-01: "B: amendment"); `Status` unchanged. | **structural** |
> | 2026-12-07 | Rewritten as three general engine options any record type can use (folder records, name-derived ids, field patterns and lengths), with skills and commands as `urzua init` profiles; retitled; lifecycle, authority, revision log and evidence shown as existing capabilities with their records; decisions 1172, the Phase 1 placement and the agreed model recorded with their sources; open questions narrowed to the id grammar and eval-result evidence. `Status` unchanged. **Why:** the maintainer, relayed by central on 2026-12-07: "we're trying to make this a general engine, not specific to skills or anything. It's just specific to linting records. A skill is just a type of record that can be configured", and "I'm trying to not make this skill specific remember like it's just general purpose like it could be used for ADR skills any kind of structured prose type of stuff." | **substantive** |
> | 2026-12-07 | Name-derived ids moved out to `RFC-54`: option 2 reduced to a pointer there, the sketch's `identity: {from: name}` lines marked as depending on it, the open questions on a separate RFC and on the id grammar removed (the grammar is now `RFC-54`'s), decision 1195 recorded, and the H1 retitled to the two options this RFC keeps. `Status` unchanged. **Why:** decision 1195 (org status page, 2026-12-07), the maintainer's answer: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". | **substantive** |
> | 2026-12-07 | Option 4, declared evidence categories, added to the Proposal and the Summary, and the eval-result question moved from Open questions to Decided, leaving none open; the public precedent described without naming an outside project. `Status` unchanged. **Why:** decision 1206 (org status page, 2026-12-07), the maintainer's answer: "C: make evidence categories declarable under embodiment.tiers now, so any type can declare a result category". | **substantive** |
> | 2026-12-08 | Option 3 and the profile sketch now use `field_formats`, the key `MILE-381` shipped, instead of an illustrative `field_shapes`; the sketch's `equals: id` moved to a comment pointing at `RFC-54`'s field equal to the id, which is unbuilt; the stale "illustrative key names" sentence removed. `Status` unchanged. **Why:** an independent review of #722 found the sketch used a key that does not exist and mixed a shipped option with an unbuilt one (`docs/reference/config.md`, `field_formats`). | **substantive** |
