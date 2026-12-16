---
Stable-Id: 01M98XGP2YCPET63WJ1AQEJQMV
Status: InProgress
Phase: '1'
Track: engine-extensibility
Blocked-on: —
Implements: RFC-52, ADR-111
Priority: P0
Target: 2026-12-17
---
# 405 — Configuration can declare evidence categories any record may cite

## What

Build `RFC-52`'s option 4: a configuration declares an evidence category beyond the built-in `spec`, `code`, `test` and `record` under `embodiment.tiers`, and any record type may cite it in `Realized-by`, pinned like any locator. urzua reads the cited file and never runs it.

## Why

Evidence categories are fixed in code (`rules/embodiment.rs`, `parse_realized_by`), and a locator with any other prefix is dropped without a word, so a record whose proof is a result file (an eval run, a benchmark output) cannot carry that proof as evidence. Decision 1206 (org status page, 2026-12-07), the maintainer's answer: "C: make evidence categories declarable under embodiment.tiers now, so any type can declare a result category".

## Done means

- A category declared under `embodiment.tiers` (for example `result`) is accepted in `Realized-by` by every record type, and a pinned locator of that category counts as evidence at the tier the declaration gives it, shown by `urzua check` and `urzua explain` on a fixture. — evidence: test:rust/crates/urzua-cli/tests/declared_evidence_category_integration.rs#a_declared_category_is_evidence_at_its_tier_for_every_record_type@sha256:fd028d94183b4b86e43c5bdbb4a6897d9a099480b1224751872aed0342a0f1e5
- Editing a pinned result file is reported as drift, as for any pinned locator, by a test that edits the file after pinning it. — evidence: test:rust/crates/urzua-cli/tests/declared_evidence_category_integration.rs#editing_a_pinned_result_file_is_drift@sha256:1e565c6e3d350f9c9782b82eac1f4f2c469f284e4c75c15ad122c5defad5d544
- A `Realized-by` locator whose prefix neither a built-in nor a declared category names is a finding naming the prefix and the record, not dropped silently (`SPEC-1`). — evidence: test:rust/crates/urzua-cli/tests/declared_evidence_category_integration.rs#a_prefix_no_category_names_is_a_finding_naming_the_prefix_and_the_record@sha256:835f21a6aaa0f237cde20d5ccf12eba12b0e649116daaed6d60f00cb2db3a7f8
- A configuration that declares no extra category reports exactly as before, shown by this repository's own `urzua check docs/` before and after.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`. **Why:** decision 1206 (org status page, 2026-12-07), the maintainer's answer: "C: make evidence categories declarable under embodiment.tiers now, so any type can declare a result category". | **structural** |
> | 2026-12-08 | `Blocked-on` moved from `RFC-52` to `ADR-111`, the `Proposed` ADR that decides it. `Status` unchanged. **Why:** the maintainer accepted `RFC-52` and `RFC-54` on the org status page (tasks 1494 and 1495, 2026-12-08), and decision 1195 (org status page, 2026-12-07) set the order of an accepted RFC, then its ADR, then the build: "A: a separate RFC for name-based ids, then an ADR, then MILE-380". | **structural** |
> | 2026-12-08 | `Blocked-on` cleared and `Implements` gains `ADR-111`: the ADR it waited on is accepted. `Status` unchanged. **Why:** the maintainer accepted `ADR-111` on the org status page (task 1828, 2026-12-08, commit a0d3d1d). | **structural** |
> | 2026-12-10 | Partly delivered by #764; `Status` stays as the engine computes it and no `Realized-by` is set. Items 1 to 3 carry evidence (the tests of `declared_evidence_category_integration.rs`, each run and passing on `main`). Remaining: item 4, whose only evidence is a one-off comparison of `urzua check docs/` before and after, recorded in #764's description and not in any test or locator. **Why:** an item is met by evidence a later reader can run, so item 4 stays open until it has some. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: rust/crates/urzua-cli/tests/declared_evidence_category_integration.rs#a_declared_category_is_evidence_at_its_tier_for_every_record_type@sha256:fd028d94183b, rust/crates/urzua-cli/tests/declared_evidence_category_integration.rs#editing_a_pinned_result_file_is_drift@sha256:1e565c6e3d35, rust/crates/urzua-cli/tests/declared_evidence_category_integration.rs#a_prefix_no_category_names_is_a_finding_naming_the_prefix_and_the_record@sha256:835f21a6aaa0 Reason: Evidence added for the items #764 and #795 delivered; each named test run and passing on main **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 4 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
