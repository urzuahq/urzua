---
Stable-Id: 01M8J9BDJW3G7Q9M7RV4J47FBS
Status: Fixed
Found-in: "urzua 0.4.15, the editor hook on a Write of a bug record filed Fixed with its fix (pull request 665), 2026-11-28"
Realized-by: test:rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_info_finding_is_not_listed_as_a_warning@sha256:af8c5808b7c7f6d76dd60745650ce64b722f0d26bb104a5441dfaef6821ea861
---
# 240 — The editor hook lists info findings under Warnings, so a deliberately non-gating finding reads as one to act on

## What was wrong

Filing a bug record with its fix (pull request 665), the editor hook first blocked the record at `Status: Open` with `status.delivery-agreement` ("set Status to 'Fixed'"). After the agent set `Fixed`, it showed `header.scaffold-mismatch` under "Warnings (shown, not blocking)": "'Status' is 'Fixed' where urzua new writes 'Open' ... if the difference is deliberate, waive this finding". The agent read this as two opposite instructions and reported a rule conflict.

There is no conflict. `.urzua/config.yaml` keeps `header.scaffold-mismatch` at `info` on purpose: "At info: it measures, and does not gate ... (milestones created Done, bugs filed Fixed), which is how its agents legitimately work (MILE-103)". The defect is in the hook's presentation. `standing_note` in `rust/crates/urzua-cli/src/harness/run.rs` prints every non-error finding under the one heading "Warnings (shown, not blocking)", because `others` keeps every severity but `Error`. So an `info` finding reads as a warning, and its text, which suggests a waiver, reads as advice to act on.

## Why nothing caught it

No test asserts how the hook's note labels an `info` finding beside a `warning`. The two levels were collapsed under one label: the distinct-states shape this project tracks (`BUG-125`).

## Fix

The hook shows `info` findings under their own heading, "Info (reported, never blocking)", apart from "Warnings (shown, not blocking)". A verdict whose only findings are `info` is `allow`, not `allow-with-warnings`. They stay visible, so the hook does not hide what the repository chose to measure.

## References

`rust/crates/urzua-cli/src/harness/run.rs` (`standing_note`, the `others` filter); `.urzua/config.yaml` (`header.scaffold-mismatch: info`); `MILE-103`; `ADR-87` (levels).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-28 | Filed as Open for the backlog. | **structural** |
| 2026-12-10 | Fixed: the hook lists `info` findings under their own heading and no longer reports an info-only edit as a warning. | **structural** |
| 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_info_finding_is_not_listed_as_a_warning@sha256:af8c5808b7c7 Reason: an info-level section.required finding appears under an Info heading, not Warnings, and the verdict is allow **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
| 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
