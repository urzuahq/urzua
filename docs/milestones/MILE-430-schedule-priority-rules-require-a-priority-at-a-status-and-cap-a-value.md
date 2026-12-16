---
Stable-Id: 01M9WZWD2TC81MBWYT40M7MEC0
Status: Done
Phase: '1'
Track: roadmap
Implements: ADR-82
Blocked-on:
---
# 430 — Schedule priority rules: require a priority at a status and cap a value

## What

Two opt-in keys under a type's `schedule`: `require_priority` lists the statuses at which a record must state its priority, and `max_in` caps how many records of the type that are not done may hold a priority value. Each has its own rule, `schedule.priority-missing` and `schedule.priority-cap`, off until a type declares the key and `warn` once it does.

## Why

None of this repository's 198 Planned milestones carries a `Priority`, so `urzua roadmap` has nothing to order the ready set by. The request, relayed by the org orchestrator on 2026-12-15, was "Roadmap hygiene, from the user (we are losing track)"; the maintainer's decision 3813 was "Yeah, I think we should have permissive by default, and they can opt in for more strictness." So a repository chooses whether to require a priority and how many records may share the top one.

## Done means

- A type declaring `schedule.require_priority` gets a `schedule.priority-missing` finding for a record at a listed status whose priority is missing or blank, a placeholder, or pending, each worded apart; a type declaring none is not examined and the population counts what was. — evidence: test:rust/crates/urzua-cli/tests/schedule_priority_integration.rs#a_listed_status_without_a_real_priority_is_a_finding_in_each_field_state@sha256:0a8b213c6e9d9196604cb8e1abfbba81536e49196eb4b4a7aabf98f27c1d9be2
- A type declaring `schedule.max_in` gets one `schedule.priority-cap` finding per priority value held by more records that are not done than its cap, naming the count, the cap and the records; a count at the cap is clean. — evidence: test:rust/crates/urzua-cli/tests/schedule_priority_integration.rs#more_open_records_than_the_cap_is_one_finding_naming_count_cap_and_records@sha256:177e9ac7d7e2862d4ec9842c58b0f0aab3dc7af594e641749a930c13fb531d1c
- A status the type does not declare, a priority value not in `priority_order`, a non-positive cap, or either key without `schedule.priority` is a load error naming the key. — evidence: test:rust/crates/urzua-cli/tests/schedule_priority_integration.rs#a_bad_declaration_is_refused_at_load_naming_the_key@sha256:8000cfaa308c2308aa307ed3c9e555a9419fbbcda6ad3247551ced5bb41cb3ff

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-cli/tests/schedule_priority_integration.rs#a_listed_status_without_a_real_priority_is_a_finding_in_each_field_state@sha256:0a8b213c6e9d, test:rust/crates/urzua-cli/tests/schedule_priority_integration.rs#more_open_records_than_the_cap_is_one_finding_naming_count_cap_and_records@sha256:177e9ac7d7e2, test:rust/crates/urzua-cli/tests/schedule_priority_integration.rs#a_bad_declaration_is_refused_at_load_naming_the_key@sha256:75c3e4a17845 Reason: the new integration tests prove the two schedule priority rules and the load errors **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-15 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 3 items resolved), lowest evidence tier Verified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-15 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/schedule_priority_integration.rs#a_bad_declaration_is_refused_at_load_naming_the_key` (lines 249-304) 75c3e4a17845 -> 8000cfaa308c. Reason: the refusal test gains the empty max_in case and a type with no finishing status refused for max_in; the other assertions are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Done means item 3 omits two of `max_in`'s refusals, a type whose `statuses` declare no finishing status (`success` or `failure`) and the empty-key refusals (an empty `max_in` or `require_priority`); its text is kept as written. The pinned test `a_bad_declaration_is_refused_at_load_naming_the_key` covers both. | **structural** |
