---
Stable-Id: 01M98D7EKF7JNZMKPK8BHGH0N1
Status: Done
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

- `urzua init --types skill` writes a `skill` record type with `layout: folder`, `entry: SKILL.md`, `identity: {from: name}`, required `name` and `description`, `name` matching `^[a-z0-9]+(-[a-z0-9]+)*$` with at most 64 characters and equal to the id, and `description` of at most 1024 characters with no XML tag; an integration test reads the written `.urzua/config.yaml`. — evidence: test:rust/crates/urzua-cli/tests/init_profiles_integration.rs#the_skill_profile_writes_a_folder_type_with_name_ids_and_field_formats@sha256:dd5e77d372bade183f3a4788de294f7460d20d2353ada291c97c283ab1503a57, code:rust/crates/urzua-cli/src/commands/init_greenfield.rs@sha256:28b45a5161079f2fcd1d0d30dafe821df4ce6b79611c3ab0b5318c267d04196f
- `urzua init --types command` writes a `command` record type with `layout: file`, `identity: {from: name}` and a required `description`; an integration test reads the written `.urzua/config.yaml`. — evidence: test:rust/crates/urzua-cli/tests/init_profiles_integration.rs#the_command_profile_writes_a_file_type_with_name_ids@sha256:42c5ce1855c74aa93bf59709a910c3c1f96ffd00e89697c7667b3e87366d2bea
- `urzua check` on a fixture skill corpus reports a `name` over 64 characters, a `name` that differs from its folder, a `description` holding an XML tag, a folder without `SKILL.md`, and a missing referenced attachment, each as a finding, and passes a valid skill. — evidence: test:rust/crates/urzua-cli/tests/init_profiles_integration.rs#a_skill_corpus_reports_each_violation_and_passes_a_valid_skill@sha256:25764bee57fbfbf082f4d7cc206b9aed18938bfe9c315640f44c5a1efe2b08cf
- The fixture test above passes unchanged with the type renamed (for example to `agent-skill`), showing that no engine code branches on a type named `skill` or `command`; both exist only as profile data. — evidence: test:rust/crates/urzua-cli/tests/init_profiles_integration.rs#the_same_corpus_under_a_renamed_type_reports_the_same@sha256:67b34d792d120a30c5ec594637ab29d36582b0dd3e11f6bcc8a4a1b3ae512de6
- `SPEC-5`'s profile table lists `skill` and `command`, with their required fields and lifecycle. — evidence: spec:docs/specs/SPEC-5-urzua-init.md
- The `skill` and `command` profile documentation tells agents to always pass `--name` to `urzua new`, deriving a name from the title being a convenience for people (`RFC-54`). — evidence: spec:docs/specs/SPEC-5-urzua-init.md, test:rust/crates/urzua-cli/tests/init_profiles_integration.rs#new_takes_the_given_name_for_each_profile@sha256:107af0db65d1c4124845c730d6646d44844bffd6e616ad0f40cd1698eb3c9f5e
- This repository's `.urzua/config.yaml` declares `.claude/commands/` and `plugins/claude-code/commands/` as one `command` type, and `urzua check docs/` (or the configured scope) examines every command file, shown by the report's population. — evidence: code:.urzua/config.yaml#record_types::command@sha256:d01881a9788bf2879164077c01441876afe2376ee5bc04299d7320f61a0da71a, spec:docs/specs/SPEC-27-the-command-record-type.md
- The commands copied into both directories are reported as duplicate ids, and each is resolved (one copy made the source, or the copy removed or waived with a reason) so this repository's own check stays at zero standing warnings. — evidence: record:docs/waiver/WAIVER-0054-identity-collision-in-claude-commands-amend-md.md, record:docs/waiver/WAIVER-0058-identity-collision-in-plugins-claude-code-commands-amend-md.md, spec:docs/specs/SPEC-27-the-command-record-type.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`. **Why:** `RFC-52`'s profiles and Dogfood section, asked for by central on 2026-12-07; decision 1172 (org status page, 2026-12-07): "A: a 'skill' profile in urzua init, no skill-specific engine code"; decision 1195 (same day) puts name ids in `RFC-54`, so this waits on it. | **structural** |
> | 2026-12-07 | Done means gains the profile-documentation item telling agents to pass `--name` (`RFC-54`). `Status` unchanged. **Why:** the maintainer, relayed by central on 2026-12-07: "happy with added 2 safeguards". | **structural** |
> | 2026-12-09 | Items 1 to 6 of Done means are delivered by this change: the `skill` and `command` profiles, their integration tests, the fixture skill corpus test (also under a renamed type), `SPEC-5`'s table and the `--name` instruction. Items 7 and 8, this repository's own `.urzua/config.yaml` and the duplicate commands, remain; no `Realized-by` locator is set and `Status` is unchanged. **Why:** a partial delivery is recorded without evidence of the whole. | **structural** |
> | 2026-12-09 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 7 locators pinned, 1 file-level, 6 scoped. Evidence: rust/crates/urzua-cli/tests/init_profiles_integration.rs#the_skill_profile_writes_a_folder_type_with_name_ids_and_field_formats@sha256:dd5e77d372ba, rust/crates/urzua-cli/src/commands/init_greenfield.rs@sha256:28b45a516107, rust/crates/urzua-cli/tests/init_profiles_integration.rs#the_command_profile_writes_a_file_type_with_name_ids@sha256:42c5ce1855c7, rust/crates/urzua-cli/tests/init_profiles_integration.rs#a_skill_corpus_reports_each_violation_and_passes_a_valid_skill@sha256:25764bee57fb, rust/crates/urzua-cli/tests/init_profiles_integration.rs#the_same_corpus_under_a_renamed_type_reports_the_same@sha256:67b34d792d12, rust/crates/urzua-cli/tests/init_profiles_integration.rs#new_takes_the_given_name_for_each_profile@sha256:107af0db65d1, .urzua/config.yaml#record_types::command@sha256:d01881a9788b Reason: MILE-402 delivered: items 1-6 by #778 (init skill and command profiles), items 7-8 by this change (the command type in .urzua/config.yaml, SPEC-27, and waivers for the four duplicated commands per decision 2162) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-09 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (7 of 8 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-09 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (8 of 8 items resolved) computes to Specified` -- stated `InProgress` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-09 | Items 7 and 8 of Done means are delivered by urzuahq/urzua#784: this repository's `.urzua/config.yaml` declares the `command` type (Apply 2186, `SPEC-27`), and the four duplicated commands are waived (`WAIVER-0054` to `WAIVER-0061`, decision 2162). With all eight items evidenced, `Status` is `Done`. **Why:** the milestone's delivering pull request records its own delivery (AGENTS.md, "A record's Status: who sets it"). | **structural** |
