---
Stable-Id: 01M8J8JZ27C10GQABK3V87ZS0P
Status: Done
Phase: '1'
Track: accountability-identity
Blocked-on: —
Realized-by: test:rust/crates/urzua-cli/tests/authority_integration.rs#require_evidence_expected_fails_closed_only_where_an_actors_file_was_expected@sha256:6f8c1c042e2d2b69ff900a8564389a9c87039091827af0ae0d5f14aceeb9c18d, test:rust/crates/urzua-cli/tests/decider_table_integration.rs#the_pull_request_cannot_weaken_require_evidence_to_or_from_expected@sha256:53ec1b9d869dc7a2010666f5401741a0e5c7ac6e13a6772a2d52412db5a193b9, code:rust/crates/urzua-core/src/config.rs#RequireEvidence@sha256:276469bd9efd4b80886049aae8ab5391c6373f3222f39c1ca63b45d62b1b2b48
---
# 375 — require_evidence is scoped to the runs that should have an actors file

## What

A repository can make `diff.decider-required` fail closed when a pull-request run has no actors file, without also failing the runs that never have one: a merge-queue run, a local `urzua check --base` and the pre-commit hook. Which mechanism does it (a flag the gate action passes, an option naming the runs, or something else) is decided when this is built.

## Why

`require_evidence: true` is a rule option in `.urzua/config.yaml`, so it applies to every `--base` run (`rust/crates/urzua-core/src/rules/decider.rs`). With it on:
- a `merge_group` run writes no actors file (it has no pull request number), so every gated pull request fails in the queue after passing its own run;
- a local run errors on a maintainer's own hand-made acceptance.

With it off, an actors API outage in pull-request CI passes a gated change as `info` with a warning. Adopters therefore choose between failing open in CI and failing every run that has no actors file.

The case arose on 2026-11-28 while reviewing the org's setup prompt, where a review suggested recommending `require_evidence: true`. The recommendation given was to leave it the adopter's choice because of these costs. Filing this was approved through the org orchestrator the same day ("Yes, file the milestone ... Planned").

## Done means

- A configuration exists that makes a pull-request run with `--actors` expected but absent report a gated change at the rule's level, while a `merge_group` run and a local `urzua check --base` with no actors file still report it as `info`. Integration tests in `rust/crates/urzua-cli/tests/` show all three runs. — evidence: test:rust/crates/urzua-cli/tests/authority_integration.rs#require_evidence_expected_fails_closed_only_where_an_actors_file_was_expected@sha256:6f8c1c042e2d2b69ff900a8564389a9c87039091827af0ae0d5f14aceeb9c18d, test:rust/crates/urzua-cli/tests/decider_table_integration.rs#the_pull_request_cannot_weaken_require_evidence_to_or_from_expected@sha256:53ec1b9d869dc7a2010666f5401741a0e5c7ac6e13a6772a2d52412db5a193b9
- `docs/reference/ci.md` and SPEC-2's `diff.decider-required` row state which runs fail closed under the new setting and which do not. — evidence: spec:docs/reference/ci.md, spec:docs/specs/SPEC-2-urzua-check.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-28 | Filed as Planned. | **structural** |
> | 2026-12-10 | Built: `require_evidence: expected` with `check --actors-expected`, which only a run marked by its caller fails closed under; merge-queue, local and pre-commit runs pass no flag and stay `info`. `docs/reference/ci.md` and SPEC-2 state which runs fail closed. The gate action passing the flag is a protected path and is filed as `MILE-419`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: rust/crates/urzua-cli/tests/authority_integration.rs#require_evidence_expected_fails_closed_only_where_an_actors_file_was_expected@sha256:6f8c1c042e2d, rust/crates/urzua-cli/tests/decider_table_integration.rs#the_pull_request_cannot_weaken_require_evidence_to_or_from_expected@sha256:e3b2e80ac507, rust/crates/urzua-core/src/config.rs#RequireEvidence@sha256:276469bd9efd Reason: Pins the evidence MILE-375 is built on **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: rust/crates/urzua-cli/tests/authority_integration.rs#require_evidence_expected_fails_closed_only_where_an_actors_file_was_expected@sha256:6f8c1c042e2d, rust/crates/urzua-cli/tests/decider_table_integration.rs#the_pull_request_cannot_weaken_require_evidence_to_or_from_expected@sha256:e3b2e80ac507 Reason: Pins the Done-means evidence MILE-375 is built on **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 2 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/decider_table_integration.rs#the_pull_request_cannot_weaken_require_evidence_to_or_from_expected` (lines 641-671) e3b2e80ac507 -> c00be62f6c40. Reason: the_pull_request_cannot_weaken_require_evidence_to_or_from_expected also asserts the base-stricter notice, through a stricter_evidence_notice helper added beside it (review finding on PR #821); its fixtures and other assertions are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | The second Done-means item names `docs/reference/ci.md` as evidence beside SPEC-2: this PR adds its "Failing closed when the actors file is missing" table (review of PR #821). | **structural** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/decider_table_integration.rs#the_pull_request_cannot_weaken_require_evidence_to_or_from_expected` (lines 644-672) c00be62f6c40 -> 53ec1b9d869d. Reason: the test commits the pull request's edit before it checks, since a run with an actors file refuses one nobody committed; what it asserts is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
