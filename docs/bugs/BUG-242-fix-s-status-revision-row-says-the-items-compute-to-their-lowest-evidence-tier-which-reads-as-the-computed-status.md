---
Stable-Id: 01M8R8SY30JKF3G5G2JWG10XQG
Status: Fixed
Found-in: "urzua 0.4.17, `urzua harness record done` on MILE-319, 2026-12-01; read in the pull request that closed MILE-319"
Realized-by: test:rust/crates/urzua-cli/tests/done_items_integration.rs#a_status_row_names_the_lowest_evidence_tier_and_not_a_second_computed_value@sha256:7feb8925807acc5dc7f20cc4d05c806f53a065c8b1fcf7c80ca1ef717b0faaa9
---
# 242 — fix's status revision row says the items compute to their lowest evidence tier, which reads as the computed status

## What was wrong

When `urzua fix --apply` writes a status a record's delivery items compute, its revision row reads, for MILE-319:

> recomputed `Status` from `the Done means items (4 of 4 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `Done`.

The status written is `Done`. `Specified` is the lowest evidence tier among the resolved items (`DeliveryJudgement::tier` in `rust/crates/urzua-core/src/rules/status.rs`, from `ItemsJudgement::tier` in `rust/crates/urzua-core/src/rules/delivery_items.rs`; one MILE-319 item cites a `spec:` locator), not a status. `fix.rs` builds the evidence text as `"{evidence} computes to {tier}"`, so the row says the items compute to one value and then names a different computed value. A reader checking the row cannot tell which one the engine meant. At least 21 revision rows in this repository carry the wording, among them rows reading "11 of 11 items resolved ... computes to Specified" beside a computed `Done`.

## Why nothing caught it

No test asserts the text of a status repair's revision row against the status it writes. The tier and the status share one sentence, and both are words from declared vocabularies, so the row reads as well formed. It was found by a person reading the row against the record.

## References

- `rust/crates/urzua-core/src/fix.rs`, the `Repair` built for a delivery disagreement (`evidence: format!("{} computes to {}", ...)`) and the revision row that quotes it. The wording dates from #234 (MILE-183).
- MILE-319's revision log, the row written on 2026-12-01.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** found reading MILE-319's tool-written row in #679; the defect is in the row's wording, and the status the engine wrote is right. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/done_items_integration.rs#a_status_row_names_the_lowest_evidence_tier_and_not_a_second_computed_value@sha256:7feb8925807a Reason: the test applies fix to a milestone whose items all resolve and asserts the row names the lowest evidence tier and has no 'computes to' **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
