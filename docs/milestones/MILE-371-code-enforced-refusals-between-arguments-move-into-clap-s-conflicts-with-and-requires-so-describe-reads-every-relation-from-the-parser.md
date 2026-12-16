---
Stable-Id: 01M85VXPCSYBW4WES6G7KTYSCM
Status: InProgress
Phase: '1'
Track: integrations
Implements: ADR-108
Depends-on: MILE-365
Blocked-on:
Priority: P1
Target: 2026-12-18
---
# 371 — Code-enforced refusals between arguments move into clap's conflicts_with and requires, so describe reads every relation from the parser

## What

Every refusal between two arguments that is a pure conflict or a pure requirement, and is refused
today in a command's own code (`check`'s and `fix`'s and `reverify`'s usage checks, `explain
--full`, `--as-of` with `--apply` in `main.rs`), is declared to clap as `conflicts_with` or
`requires` instead, and the hand-kept `CODE_RULES` table in `commands/describe.rs` is deleted, so
`describe` reads every relation from the parser.

## Why

`describe` declares relations refused in code from `CODE_RULES` (`MILE-359`, `ADR-108`), and a test
runs every declared pair and expects a refusal. The reverse is not caught: a refusal added in code
without a `CODE_RULES` entry fails no test, and `describe` then under-states the interface. The
published agent CLI contract's maintainers, answering review on pull request #647, said `describe`
states the interface, not how the parser is built; moving the refusals into clap makes the two the
same thing. It waits on `MILE-365`, which reworks how a refused command line is reported
(`error_kind` `usage`, an `error` without the parser's usage block): moving a refusal into clap
changes its message, and that rework decides what the message is.

## Done means

- Every pure conflict and requirement listed in `CODE_RULES` is declared with clap's `conflicts_with` or `requires` in `main.rs` or `WaiveArgs`, and `CODE_RULES` no longer exists. — evidence: test:rust/crates/urzua-cli/src/commands/describe/tests.rs#the_relations_clap_declares_are_the_ones_describe_stated_before@sha256:1e88c7f6abd7a0ad338ce183c948106649d982aefd37fc1b03d2bcbc13759b76, test:rust/crates/urzua-cli/src/commands/describe/tests.rs#a_conflict_declared_to_clap_is_stated_without_a_table_entry@sha256:f09a95ff1d0acdb10b1b0e5ae1f2f02e34ec6976dd12951b0465b5c3a5d937b0
- `urzua describe`'s `conflicts_with` and `requires` are unchanged from before the move, shown by a test that compares them. — evidence: test:rust/crates/urzua-cli/src/commands/describe/tests.rs#the_relations_clap_declares_are_the_ones_describe_stated_before@sha256:1e88c7f6abd7a0ad338ce183c948106649d982aefd37fc1b03d2bcbc13759b76
- A refusal of one of these pairs still prints a `not-run` report, with `error_kind` `usage` once `MILE-365` has shipped. — evidence: test:rust/crates/urzua-cli/tests/agent_cli_contract_integration.rs#every_declared_relation_is_refused@sha256:9d2fbd8693a5a181c5c618fe480799638d2fd66360086cc771829460a4b70b0c, test:rust/crates/urzua-cli/tests/agent_cli_contract_integration.rs#as_of_with_apply_is_refused_before_or_after_the_subcommand@sha256:9b74760beb10afbb484644a59900c8e8392c4d1507f0728e248f43b6eada4bfe
- A "needs one of two" or "required unless" rule (`fix --apply` needs `--ids` or `--force`; `explain <path>`) stays in the argument's `means`, since the contract has no field for it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-24 | Filed as planned work: nothing built, no evidence yet. Raised by review of pull request #647: a refusal added in code without a `CODE_RULES` entry fails no test. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 4 locators pinned, 0 file-level, 4 scoped. Evidence: rust/crates/urzua-cli/src/commands/describe/tests.rs#the_relations_clap_declares_are_the_ones_describe_stated_before@sha256:1e88c7f6abd7, rust/crates/urzua-cli/src/commands/describe/tests.rs#a_conflict_declared_to_clap_is_stated_without_a_table_entry@sha256:f09a95ff1d0a, rust/crates/urzua-cli/tests/agent_cli_contract_integration.rs#every_declared_relation_is_refused@sha256:9d2fbd8693a5, rust/crates/urzua-cli/tests/agent_cli_contract_integration.rs#as_of_with_apply_is_refused_before_or_after_the_subcommand@sha256:9b74760beb10 Reason: Each cited test is the one that compares describe's relations with the pre-move table, or refuses every declared pair, or the as-of/apply refusal on both placements **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 4 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-10 | Item 4 is not claimed: `describe` already states `fix --apply` and `reverify --apply` needing `--ids` or `--force` in `requires_any`, and `explain <path>` in `required_unless`, from `CODE_REQUIRES_ANY` and `CODE_REQUIRED_UNLESS`, not from `means`, so the item's text no longer describes what exists and settling it is the maintainer's. Items 1 to 3 are delivered: every pair `CODE_RULES` listed is declared to clap, with `--as-of` against `--apply` also kept as a check on the command line in `fix_evaluation_date`, because clap does not see a global written before the subcommand. `Implements: ADR-108` added, the decided record this follows up. | **structural** |
