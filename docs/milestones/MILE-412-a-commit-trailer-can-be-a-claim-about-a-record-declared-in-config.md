---
Stable-Id: 01M9E2T61JF6CM3SFESAHW7S55
Status: Done
Phase: '1'
Track: status
Implements: —
Blocked-on: —
---
# 412 — a commit trailer can be a claim about a record, declared in config

## What

A repository can declare commit trailers (such as `Closes: MILE-N` and `Implements: MILE-N`) as a claim source for `claim.status-agreement`, beside the changeset `closes:` field it reads today. The trailer names and the verbs they claim are configuration; the engine names none, and a repository that declares no trailer behaves as before.

## Why

The maintainer asked why milestone statuses go stale when the engine is configured, relayed by central on 2026-12-09: "They shouldn't be allowed to go stale. That's what the record engine configuration is for." `status.delivery-agreement` reads only written evidence, so work that lands without anyone writing the evidence leaves the record behind: the missing piece is a claim source, not configuration. This is one of three opt-in features (`MILE-412` a claim source, `MILE-413` evidence from a commit, `MILE-414` a scheduled report); each repository turns them on in its own `.urzua/config.yaml`.

## Done means

- A configuration declaring a trailer key as a claim source makes `urzua check --base <ref>` report a commit on the range whose trailer names a record that the change does not move to a closing status, and a fixture repository with one such commit shows the finding. — evidence: code:rust/crates/urzua-core/src/rules/claim.rs#claim_status_agreement_with_trailers@sha256:1395baaf0308f480c06cf0be2a97cb6b2a0f691b246b8a8f8e2910fa2d1084cf, test:rust/crates/urzua-cli/tests/claim_trailer_integration.rs#a_declared_trailer_naming_a_record_that_stays_planned_is_a_finding_observed_failing@sha256:fcafab65e9de51a3cb9d9f91e632764135f5771bbfe7969977f33eed5ae1e743, test:rust/crates/urzua-cli/tests/claim_trailer_integration.rs#the_same_trailer_is_clean_once_the_change_moves_the_record_to_done_observed_failing@sha256:09f9e31b04d32f876208cb0cf3431e11d04c2ae107d572521703d9131bbba8f4
- A configuration that declares no trailer source reads no commit messages, shown by the existing `claim.status-agreement` tests passing unchanged. — evidence: test:rust/crates/urzua-cli/tests/claim_trailer_integration.rs#a_config_without_the_option_reads_no_trailer_observed_failing@sha256:86eacdab650e02045d3b1ebc42509a75090632772a8313de02f78f4e3b1014cd, test:rust/crates/urzua-cli/tests/claim_trailer_integration.rs#a_trailer_key_the_config_does_not_declare_is_not_read@sha256:774dd5f449a147c7aa89fb6ffb19b99cb9b657e4b07630d65b8986541f73addf
- The rule's level is configurable (`off`, `info`, `warn`, `error`) like any other rule, and `docs/reference/config.md` documents the declaration. — evidence: spec:docs/reference/config.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Planned`. **Why:** decision 2023 (org status page, 2026-12-09), the maintainer's answer: "a: file R1, R2, R3 as MILEs and build them; repos turn them on in config". | **structural** |
> | 2026-12-09 | Evidence recorded for the work #783 delivered (`claim.status-agreement`'s `trailers` option, `claim_trailer_integration.rs`, `docs/reference/config.md`); #783 left `Status` at `Planned`. Recorded here because `MILE-413` depends on it. | **structural** |
> | 2026-12-09 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 5 locators pinned, 0 file-level, 5 scoped. Evidence: rust/crates/urzua-core/src/rules/claim.rs#claim_status_agreement_with_trailers@sha256:1395baaf0308, rust/crates/urzua-cli/tests/claim_trailer_integration.rs#a_declared_trailer_naming_a_record_that_stays_planned_is_a_finding_observed_failing@sha256:fcafab65e9de, rust/crates/urzua-cli/tests/claim_trailer_integration.rs#the_same_trailer_is_clean_once_the_change_moves_the_record_to_done_observed_failing@sha256:09f9e31b04d3, rust/crates/urzua-cli/tests/claim_trailer_integration.rs#a_config_without_the_option_reads_no_trailer_observed_failing@sha256:86eacdab650e, rust/crates/urzua-cli/tests/claim_trailer_integration.rs#a_trailer_key_the_config_does_not_declare_is_not_read@sha256:774dd5f449a1 Reason: Pinned the rule, tests and reference doc #783 merged for MILE-412 (ba921612), each read against its item **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-09 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 3 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
