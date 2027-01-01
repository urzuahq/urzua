---
Stable-Id: 01M8JAZCZ50HF31WQ06FEXP7SM
Status: Done
Phase: '1'
Track: integrations
Blocked-on: —
---
# 376 — init offers a milestone profile, so an adopter declares planned work without hand-writing the type

## What

`urzua init --types` offers a built-in `milestone` profile beside `adr`, `rfc`, `spec` and `prd`. It writes the type out as visible configuration (statuses, required fields, sections, `pointer_fields` and `narrative_fields`) with a starter template, so a repository with no records can track planned work without writing the type by hand.

## Why

Planning the org site repository's adoption on 2026-11-29 showed the gap. That repository needs an ADR and a milestone as its first two records, but `init --types` accepts only `adr`, `rfc`, `spec` and `prd` (`rust/crates/urzua-cli/src/commands/init_greenfield.rs`, `profile`). The milestone type therefore has to be copied by hand from this repository's `.urzua/config.yaml`, and a type declaring either `pointer_fields` or `narrative_fields` that omits the other is a `config.pointer-declaration-missing` finding. An adopter who wants to replace a hand-written backlog with records meets the hardest setup step first. Filing this was approved through the org orchestrator the same day ("Yes to filing both milestones as Planned").

## Done means

- `urzua init --types adr,milestone --dir docs` in an empty repository writes a configuration that declares a `milestone` type and a starter template, and `urzua check docs/` then passes on a milestone made with `urzua new milestone`. An integration test in `rust/crates/urzua-cli/tests/` runs those commands. — evidence: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#the_milestone_profile_declares_the_type_and_check_judges_a_record_of_it@sha256:b52ed4405de854d9798accdead501d01883a439c47cf65c3657adadd327d075c, code:rust/crates/urzua-cli/src/commands/init_greenfield.rs@sha256:3835822da1f9de7c1f20092cc381619784a13a5075770fc89653ff90710b24b9
- `urzua init --help` and `docs/reference/adopt.md` list `milestone` among the profiles. — evidence: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#init_help_and_the_adopt_guide_list_the_milestone_profile@sha256:a4fb30c414c1761960453dd177cb6c604d02bb1219c1706ff7b35171c6e7bbd2

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-29 | Filed as Planned. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 1 file-level, 2 scoped. Evidence: rust/crates/urzua-cli/tests/init_greenfield_integration.rs#the_milestone_profile_declares_the_type_and_check_judges_a_record_of_it@sha256:b52ed4405de8, rust/crates/urzua-cli/src/commands/init_greenfield.rs@sha256:336a3d5d15f5, rust/crates/urzua-cli/tests/init_greenfield_integration.rs#init_help_and_the_adopt_guide_list_the_milestone_profile@sha256:a4fb30c414c1 Reason: Pin the evidence cited for the init milestone profile **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 2 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 336a3d5d15f5 -> a4476f68fb6e. Reason: init_greenfield.rs: the milestone profile now also declares progress and initial (Planned, Done) as SPEC-6 sets them and writes the sequencing pair under relation_pairs and roadmap with the three sequence rules; other profiles are written exactly as before; also init_greenfield_integration.rs: tests added for the sequence rules, the lifecycle and the revision log, none removed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` a4476f68fb6e -> 42a2b22530e2. Reason: init_greenfield.rs: the adr, rfc and prd profiles declare Supersedes and Superseded-by, the supersession pair, statuses.superseded and the rules that hold them, in config and template; the milestone, spec, skill and command profiles are written as before **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 42a2b22530e2 -> 597d1536a50a. Reason: init_greenfield.rs: a profile whose template carries no revision log (skill and command) is written with revision_log: {required: false}; the other five profiles are written as before (BUG-325) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 597d1536a50a -> 887da5aa4ee2. Reason: commands/init_greenfield.rs: the folders it makes are noted for the folder sync (BUG-328); what init writes is unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 887da5aa4ee2 -> 67d4a7403f24. Reason: commands/init_greenfield.rs: templates, folders and the configuration are written through the shared check; what they hold is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 67d4a7403f24 -> 3835822da1f9. Reason: commands/init_greenfield.rs: every file is judged before the first is written; what the files hold is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
