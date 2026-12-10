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

- `urzua audit` is an unknown command, and the changelog names `check` as the replacement. — evidence: test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#audit_is_an_unknown_command_that_names_check@sha256:98f1c710f9142ef34cd20fb59030902135d56b49705be658f0bb86b7f8dad044, spec:docs/specs/SPEC-11-urzua-audit.md
- No documentation page, hook or action calls `audit`. — evidence: test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#describe_and_help_list_no_audit@sha256:81e7feceb3ccf6d34f3825d385e822196a277826d8ea46dcac9b0bb0f7d7e732, test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#a_hook_that_runs_audit_is_refused_and_names_check@sha256:27a870286a7c86113432e21f6f4a6ec7d69e61d0aced21b5c2e16acb1e255090

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#audit_is_an_unknown_command_that_names_check@sha256:98f1c710f914, test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#describe_and_help_list_no_audit@sha256:81e7feceb3cc, test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#a_hook_that_runs_audit_is_refused_and_names_check@sha256:27a870286a7c Reason: Pinned the tests that show the removal: audit_removed_integration.rs asserts audit is an unknown command that names check, describe and help list no audit, and a configured hook that runs audit is refused naming check; SPEC-11 states the removal and what a caller does now. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 2 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
