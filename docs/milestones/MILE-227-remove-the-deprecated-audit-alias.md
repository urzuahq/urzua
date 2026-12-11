---
Stable-Id: 01M7FVTZWERYF4SQ5WEMK3990A
Status: Done
Phase: '1'
Track: schema-governance
Blocked-on: null
---
# 227 — Remove the deprecated audit alias

## What

Remove the `audit` command, whose removal the binary already announces.

## Why

the audit of 2026-11-15 found `audit` deprecated with removal announced and no record tracking the removal.

## Done means

- `urzua audit` is an unknown command. — evidence: test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#audit_is_an_unknown_command_that_names_check@sha256:98f1c710f9142ef34cd20fb59030902135d56b49705be658f0bb86b7f8dad044, spec:docs/specs/SPEC-11-urzua-audit.md
- The changelog names `check` as the replacement. — waived: process-outcome -- a changeset fragment is consumed by the release, and no durable file evidences it before CHANGELOG.md is written; the PR that delivered this milestone added `.changeset/remove-the-audit-command.md`, whose heading and text name `check`, and the release notes carry it
- No documentation page, hook or action calls `audit`. — evidence: test:rust/crates/urzua-cli/tests/doc_commands_integration.rs#every_documented_urzua_command_runs_against_a_fixture@sha256:bbca664bbb9e55d2233c5d1961149440795686fdd1cd61e62a4d30dba29394e2, test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#describe_and_help_list_no_audit@sha256:81e7feceb3ccf6d34f3825d385e822196a277826d8ea46dcac9b0bb0f7d7e732, test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#a_hook_that_runs_audit_is_refused_and_names_check@sha256:27a870286a7c86113432e21f6f4a6ec7d69e61d0aced21b5c2e16acb1e255090

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#audit_is_an_unknown_command_that_names_check@sha256:98f1c710f914, test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#describe_and_help_list_no_audit@sha256:81e7feceb3cc, test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#a_hook_that_runs_audit_is_refused_and_names_check@sha256:27a870286a7c Reason: Pinned the tests that show the removal: audit_removed_integration.rs asserts audit is an unknown command that names check, describe and help list no audit, and a configured hook that runs audit is refused naming check; SPEC-11 states the removal and what a caller does now. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 2 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Done means item 1 split into two and the changelog half waived: "`urzua audit` is an unknown command" keeps its test and `SPEC-11` as evidence, and "The changelog names `check` as the replacement" is waived as `process-outcome` (CONTRIBUTING: a changeset is consumed by the release, so no record cites it); item 2 gains `doc_commands_integration.rs#every_documented_urzua_command_runs_against_a_fixture`, which runs every `urzua` command in README.md and `docs/reference` and so fails if a documentation page still calls `audit`. No test covers the gate action or other workflow files: a grep for `audit` as a word under `.github`, `.claude`, `.claude-plugin`, `plugins`, `.git-hooks` and `scripts` found no call, and that grep is the only check there is. **Why:** the first item evidenced a changelog claim with a spec, and the second named documentation, hooks and actions with tests that cover only the hook and `describe`/help. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/doc_commands_integration.rs#every_documented_urzua_command_runs_against_a_fixture@sha256:bbca664bbb9e Reason: Pinned doc_commands_integration.rs#every_documented_urzua_command_runs_against_a_fixture after reading it: it runs every urzua command in README.md and docs/reference against a fixture and fails on an unknown command, so a documentation page that still called audit would fail it; it does not read workflow, hook or action files **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
