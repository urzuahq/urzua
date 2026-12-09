---
Stable-Id: 01M8M0QB97QV7JXE2A0YHC81QS
Status: Done
Phase: '1'
Track: embodiment-model
Implements: RFC-5
Blocked-on: —
---
# 378 — Each accepted record lists the tests and proofs that cite it, and an accepted record with none is reported

## What

The reverse of `Realized-by`: for each accepted decision record (an ADR, RFC or spec at a status its type declares), urzua reports which tests or proofs cite it, and reports an accepted record that none cites.

- `urzua explain <record-id>` and `urzua export` list `evidenced_by` per record: its own `Realized-by` locators at the declared evidence tiers, and every `Verifies:` back-pointer under `test_paths` that names it, each with path, line and tier.
- A rule, `evidence.accepted-uncited`, off by default. Its population unit is the record. The eligible records are those whose type and status the configuration names, and each is examined. It reports one finding per eligible record with no citing evidence at the tiers the configuration lists. Types, statuses and tiers are all declared; none is fixed in the engine.

Current choices, which the maintainer may change (relayed through the org orchestrator on 2026-11-29, decision 296: "name it evidence.accepted-uncited, off by default; this repo declares it at info; RFCs are out of this repo's population (an accepted RFC defers to its ADR); no proof tier until a repo has proofs"):
- this repository declares the rule at `info`, over accepted ADRs and shipped specs;
- RFCs are not in this repository's population;
- no `proof` tier is declared until a repository has proofs.

## Why

The maintainer chose this as one of the first verification steps on the status page on 2026-11-29 (decision 296), with the record reading confirmed the same day.

Today the reverse direction is half built. A `Verifies: ADR-12` comment in a test file is test-tier evidence (`embodiment.back-pointer-resolution`), and 31 distinct records are cited that way. But back-pointers are only folded into a record's computed tier: `urzua graph`, `export` and `explain` do not list them, so nothing answers "which tests cite ADR-12". No rule reports an accepted decision with no test evidence either, because `status.delivery-agreement` judges milestones and bugs, not decisions. As a baseline by stated `Embodiment`, 71 of this repository's 100 accepted ADRs state a tier below Verified or none at all, which is why the rule starts at `info`.

## Done means

- `urzua explain` on an accepted record lists the tests that cite it, from `Realized-by` and from `Verifies:` comments. An integration test in `rust/crates/urzua-cli/tests/` covers a record cited only through `Realized-by`, only through a `Verifies:` comment, both, and neither. — evidence: test:rust/crates/urzua-cli/tests/evidenced_by_integration.rs#explain_lists_a_record_cited_only_through_realized_by@sha256:6ee4fa90646c32680547bdb5fc998f2e580a5942756e3aad7b601910b9eeb5ba, test:rust/crates/urzua-cli/tests/evidenced_by_integration.rs#explain_lists_a_record_cited_only_through_a_verifies_comment@sha256:544cc62f882a189e0a60db65223a6112494b9706fe072b96ca8c27b7afa3bb08, test:rust/crates/urzua-cli/tests/evidenced_by_integration.rs#explain_lists_both_sources_and_accepts_a_record_id@sha256:b5ba32e4ff1f2c3022f870e27a540342bf74384ad80569833f4713c424e4e574, test:rust/crates/urzua-cli/tests/evidenced_by_integration.rs#explain_lists_nothing_for_an_uncited_record_and_no_key_for_a_source_file@sha256:3dfbe8e8d46b08cd482a7d75ff41556311cd80118fd7b11435ccd614e5777a3e
- With `evidence.accepted-uncited` declared, a fixture's accepted record with no citing test is reported with the record as its location, and one cited only by a `Verifies:` comment is not. The report's population shows eligible against examined, so a declaration that matches no record is not read as a clean pass. — evidence: test:rust/crates/urzua-cli/tests/evidenced_by_integration.rs#the_rule_reports_an_accepted_record_no_test_cites@sha256:7df576b32aaf3afaf90eabfc9baac2e3847b9a841378a3358fbe8cfde34ff1ad, test:rust/crates/urzua-cli/tests/evidenced_by_integration.rs#a_declaration_matching_no_record_reports_eligible_zero@sha256:aa564b4a03af26f7b2b6d55e36607fce434c149dbc9ee6aeda7f7b4e6bf3474b
- `urzua export` carries `evidenced_by` per record, and the export schema documents it. — evidence: test:rust/crates/urzua-cli/tests/evidenced_by_integration.rs#export_carries_evidenced_by_per_record@sha256:b36942bcced576634ad9d9d93b4bfda582392edc62cd1a4cc672c8bc376644a5, spec:docs/specs/SPEC-1-cli.md
- This repository's `.urzua/config.yaml` declares the rule at `info` over accepted ADRs and shipped specs, and `urzua check` on this repository reports the real count. — evidence: test:rust/crates/urzua-cli/tests/own_config_integration.rs#the_own_config_reports_an_accepted_adr_or_spec_no_test_cites_at_info@sha256:213927b0554ec403a807c5f8109893fa69855da03883be910921a41ceff14b34
- SPEC-2's rule table and SPEC-3 document the rule and its options. — evidence: spec:docs/specs/SPEC-2-urzua-check.md, spec:docs/specs/SPEC-3-configuration.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-29 | Filed as Planned. | **structural** |
> | 2026-11-29 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 7 locators pinned, 0 file-level, 7 scoped. Evidence: rust/crates/urzua-cli/tests/evidenced_by_integration.rs#explain_lists_a_record_cited_only_through_realized_by@sha256:6ee4fa90646c, rust/crates/urzua-cli/tests/evidenced_by_integration.rs#explain_lists_a_record_cited_only_through_a_verifies_comment@sha256:544cc62f882a, rust/crates/urzua-cli/tests/evidenced_by_integration.rs#explain_lists_both_sources_and_accepts_a_record_id@sha256:b5ba32e4ff1f, rust/crates/urzua-cli/tests/evidenced_by_integration.rs#explain_lists_nothing_for_an_uncited_record_and_no_key_for_a_source_file@sha256:3dfbe8e8d46b, rust/crates/urzua-cli/tests/evidenced_by_integration.rs#the_rule_reports_an_accepted_record_no_test_cites@sha256:7df576b32aaf, rust/crates/urzua-cli/tests/evidenced_by_integration.rs#a_declaration_matching_no_record_reports_eligible_zero@sha256:aa564b4a03af, rust/crates/urzua-cli/tests/evidenced_by_integration.rs#export_carries_evidenced_by_per_record@sha256:b36942bcced5 Reason: First pins for the tests this PR adds as MILE-378's delivered evidence **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-11-29 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (4 of 5 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-11-29 | Partly delivered: `evidenced_by` on `explain` and `export`, the `evidence.accepted-uncited` rule and its SPEC-2, SPEC-3 and SPEC-1 documentation. Remaining: this repository's `.urzua/config.yaml` declaring the rule at `info` (a protected path, so the maintainer's change; a proposed declaration reports 72 of 125 eligible records). | **structural** |
> | 2026-12-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/own_config_integration.rs#the_own_config_reports_an_accepted_adr_or_spec_no_test_cites_at_info@sha256:ee79526bc54e Reason: First pin for the own-config test that delivers MILE-378's remaining item **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-08 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (5 of 5 items resolved) computes to Specified` -- stated `InProgress` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-08 | Delivered the remaining item: this repository's `.urzua/config.yaml` declares `evidence.accepted-uncited` at `info` over ADRs and specs at their declared `success` statuses, tier `test`; `urzua check docs/` reports 74 of 127 eligible records. | **structural** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/own_config_integration.rs#the_own_config_reports_an_accepted_adr_or_spec_no_test_cites_at_info` (lines 461-531) ee79526bc54e -> 213927b0554e. Reason: Read the diff: cargo fmt split one tuple of the expected findings across lines; the test's assertions are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
