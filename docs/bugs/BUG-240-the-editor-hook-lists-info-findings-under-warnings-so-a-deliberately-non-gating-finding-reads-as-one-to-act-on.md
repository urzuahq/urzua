---
Stable-Id: 01M8J9BDJW3G7Q9M7RV4J47FBS
Status: Fixed
Found-in: "urzua 0.4.15, the editor hook on a Write of a bug record filed Fixed with its fix (pull request 665), 2026-11-28"
Realized-by: test:rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_info_finding_is_listed_under_its_own_heading_not_as_a_warning@sha256:4bb395044f605db68f318c0d8ec815d7ded0c60f712e7a9c935ce878d8654828
---
# 240 — The editor hook lists info findings under Warnings, so a deliberately non-gating finding reads as one to act on

## What was wrong

Filing a bug record with its fix (pull request 665), the editor hook first blocked the record at `Status: Open` with `status.delivery-agreement` ("set Status to 'Fixed'"). After the agent set `Fixed`, it showed `header.scaffold-mismatch` under "Warnings (shown, not blocking)": "'Status' is 'Fixed' where urzua new writes 'Open' ... if the difference is deliberate, waive this finding". The agent read this as two opposite instructions and reported a rule conflict.

There is no conflict. `.urzua/config.yaml` keeps `header.scaffold-mismatch` at `info` on purpose: "At info: it measures, and does not gate ... (milestones created Done, bugs filed Fixed), which is how its agents legitimately work (MILE-103)". The defect is in the hook's presentation. `standing_note` in `rust/crates/urzua-cli/src/harness/run.rs` prints every non-error finding under the one heading "Warnings (shown, not blocking)", because `others` keeps every severity but `Error`. So an `info` finding reads as a warning, and its text, which suggests a waiver, reads as advice to act on.

## Why nothing caught it

No test asserts how the hook's note labels an `info` finding beside a `warning`. The two levels were collapsed under one label: the distinct-states shape this project tracks (`BUG-125`).

## Fix

The hook shows `info` findings under their own heading, "Info (reported, never blocking)", apart from "Warnings (shown, not blocking)". The verdict stays `allow-with-warnings` whenever anything is shown, so the adapter relays info findings to the agent instead of staying quiet.

## References

`rust/crates/urzua-cli/src/harness/run.rs` (`standing_note`, the `others` filter); `.urzua/config.yaml` (`header.scaffold-mismatch: info`); `MILE-103`; `ADR-87` (levels).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-28 | Filed as Open for the backlog. | **structural** |
| 2026-12-10 | Fixed: the hook lists `info` findings under their own heading and no longer labels them as warnings. | **structural** |
| 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_info_finding_is_not_listed_as_a_warning@sha256:af8c5808b7c7 Reason: an info-level section.required finding appears under an Info heading, not Warnings, and the verdict is allow **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
| 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
| 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_info_finding_is_listed_under_its_own_heading_not_as_a_warning@sha256:d5b8a7671583 Reason: an info finding shows under an Info heading, apart from a warning in a mixed edit, and the adapter relays it **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
| 2026-12-10 | Pin moved to another locator (attested by beauwilliams, identity: gh-verified, actor: agent): `rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_info_finding_is_not_listed_as_a_warning`@sha256:af8c5808b7c7f6d76dd60745650ce64b722f0d26bb104a5441dfaef6821ea861 -> `rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_info_finding_is_listed_under_its_own_heading_not_as_a_warning`@sha256:d5b8a7671583987976fb18f2397c82a7bed807c48166c96e96490473b2430670. Reason: the test now also covers a mixed warning and info edit under one heading split, and the adapter test covers the relay **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
| 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_info_finding_is_listed_under_its_own_heading_not_as_a_warning` (lines 395-436) d5b8a7671583 -> 4bb395044f60. Reason: record_edit_hook_integration.rs#an_info_finding_is_listed_under_its_own_heading_not_as_a_warning: the fixture sets editor-hook.output info: true and the test asserts each info finding is its own line tagged 'info:' and each warning a line tagged 'warning:', since the headings became one tagged line per finding (MILE-426); an info finding still never reads as a warning **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
