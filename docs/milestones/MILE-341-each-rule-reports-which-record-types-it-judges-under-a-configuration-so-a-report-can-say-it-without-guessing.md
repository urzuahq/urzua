---
Stable-Id: 01M7N42DTHNRWZWQ594JPJJJN1
Status: InProgress
Phase: '1'
Track: discoverability
Blocked-on:
Priority: P2
---
# 341 — Each rule reports which record types it judges under a configuration, so a report can say it without guessing

## What

Each rule exposes, from its own code, which record types it would judge under a given configuration and which declaration makes it so. Commands that describe a configuration read that, and no command works it out a second way.

## Why

`urzua explain --types` was built to say which rules apply to each type. Five reviews on 2026-11-17 found that statement false in a new way each round: a rule listed for a type whose records it never reads, a rule that does read them left out, a type named like a setting key tied to a rule through that key. The cause was the same every time: which records a rule judges is decided inside the rule, and any table or walk kept outside the rules drifts from it. As released in 0.4.9 the command says nothing about which rules apply and points at `urzua check`. An adopting repository's agent reported that this does not hurt in practice, so this is not urgent; it is the way to bring the statement back that the reviews did not rule out.

## Done means

- Every rule in the rule table answers, through one function the rule owns, which record types it judges under a loaded configuration and the key path of each declaration that brings a type in; the rule's own evaluation uses the same function to select records, shown by a test per rule that the types it reports are exactly the types whose records it examines on a corpus built for that purpose.
- `urzua explain --type <name>` lists the rules that judge the type, each with its level as set or defaulted and the declaring key path and line, taken only from that function; a rule that judges only under `check --base` says so. — evidence: code:rust/crates/urzua-cli/src/commands/explain_types.rs#Ctx::rules_judging@sha256:18a45d40d1bcd191d0addce6152a3f2ffe57d504599a007939506584b5801962, test:rust/crates/urzua-cli/tests/explain_types_integration.rs#a_type_lists_the_rules_that_judge_it_with_level_and_declaring_key@sha256:08f077524b8bc002a0c38d1413e0df872b98dd40e753b17aaa79342c08305ade, test:rust/crates/urzua-cli/tests/explain_types_integration.rs#a_rule_that_judges_only_under_base_says_so@sha256:ba7aeb5e5cf0cd6d2b50a15023014fef26247f72de16909f2d38a57e2ae977a0
- No command holds its own table or walk of which rule reads which declaration; a test fails when one is added.
- The capability is exercised on urzua's own `.urzua/config.yaml`: for each of its types, the rules listed equal the rules that examine at least one record of that type in a `check` run.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-18 | Initial record, `Status: Planned`. **Why:** five reviews of `urzua explain --types` on 2026-11-17 showed that which records a rule judges cannot be stated from outside the rule. | **structural** |
> | 2026-12-10 | Partly delivered; `Status` is `InProgress`, which `status.delivery-agreement` computes from one of four items resolving. Delivered: every rule answers which record types it judges and the declaring key paths (`RuleDef::judged_types`, `rust/crates/urzua-core/src/rules/judged.rs`); `explain --type` lists them (second item, evidence above); `rule-types-never-judged` and the section rules' undeclared-key notice read the same answer, so the two walks over `reads_declaration` in `rule_types.rs` and `section_structure.rs` are gone; a test builds a corpus of 28 record types and checks every rule's answer against the records it examined, plain and under `--base` (`every_rule_judges_exactly_the_types_whose_records_it_examines`, `rust/crates/urzua-cli/src/commands/judged_corpus/mod.rs`); `folder.*`, `embodiment.pin-stale` and `diff.pin-changed-unattested` now report the records they examined. Remaining, so no locator on those items: (1) a rule's evaluation does not select its records through its answer; the two agree and a test checks it, which is the second half of the first item, not the first half alone; (3) `urzua init` still walks `reads_declaration` and keeps its own list of the declarations it writes, and no test fails when a command adds a table of its own; (4) on this repository's own configuration no rule examines a type it does not list (`no_rule_examines_a_type_of_ours_that_the_capability_does_not_list`), but the converse does not hold: a rule that reads a citation, a revision log or a field a record may leave out lists every type that can carry it, and a type whose records here carry none (`bug`, `command`, `condition`, `spec`, `waiver` for the citation rules) is listed and examined by nothing, so the item's equality cannot be met by a function of the configuration alone. **Why:** `MILE-341`; the pull request is the evidence. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: rust/crates/urzua-cli/src/commands/explain_types.rs#Ctx::rules_judging@sha256:18a45d40d1bc, rust/crates/urzua-cli/tests/explain_types_integration.rs#a_type_lists_the_rules_that_judge_it_with_level_and_declaring_key@sha256:08f077524b8b, rust/crates/urzua-cli/tests/explain_types_integration.rs#a_rule_that_judges_only_under_base_says_so@sha256:ba7aeb5e5cf0 Reason: Pinned the explain --type rules_judging builder and the two integration tests that read its output: they list each enabled rule that judges the type with its level, source and declaring key paths, and mark a rule that judges only under --base. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (1 of 4 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
