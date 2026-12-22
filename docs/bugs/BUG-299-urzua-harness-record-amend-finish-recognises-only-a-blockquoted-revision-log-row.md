---
Stable-Id: 01MA3SM84CGRYKBQ9PP623D5Z9
Status: Fixed
Found-in: 'an adopter amending its ADR 0684 in daydreamsai/taskmarket pull request 8579 (2026-12-18), relayed by the org orchestrator'
Realized-by: code:rust/crates/urzua-cli/src/harness/record.rs#amendment_problems@sha256:5a52592270ae37dbe8169ba34a4448548b5d4a7116907e8779d98eaf2a2142e1, test:rust/crates/urzua-cli/tests/lifecycle_commands_integration.rs#amend_finishes_a_record_whose_revision_log_is_a_plain_table_under_the_declared_dated_form@sha256:5bb1deab01de9c0e5611de02ff193f913a9d1b2fa186b735dce5afda82fcde4e, test:rust/crates/urzua-cli/src/harness/record.rs#an_amendment_only_adds@sha256:8383a460550cebbf9e61a0d1758d582742f9330e255c93ec01e05dd5eeffc584
Implements:
---
# 299 — urzua harness record amend-finish recognises only a blockquoted revision-log row

## What was wrong

`urzua harness record amend-finish <record>` refused to finish a valid amendment of an ADR (its 0684) in
daydreamsai/taskmarket (pull request 8579, 2026-12-18) with "refusing; no added revision-log row".
That ADR's `## Revision log` is a plain section, its table not written inside a blockquote, and
`urzua check` accepts it. The adopter finished the amendment by hand.

The cause is `amendment_problems` in `rust/crates/urzua-cli/src/harness/record.rs`: it looks for a
revision-log row only as an added line starting `+> |`, which is the blockquoted form this
repository writes. A row written as a plain table line (`+| 2026-12-18 | ... |`) is not seen. The
same function also matches the amendment heading as the literal `+## Amendment (`. So
`amend-finish` hardcodes one corpus's layout where `check` reads the revision log the way the
configuration declares it. That is a type-specific assumption in Rust source, the regression
BUG-8 and ADR-44 name.

The fix: `amend-finish` decides "a revision-log row was added" with the same revision-log reader
`check` uses, so it accepts whatever `check` accepts, blockquoted or not.

## Why nothing caught it

Every test of `amend-finish` (the unit tests beside `amendment_problems` and the harness
integration tests) uses this repository's blockquoted revision log, so no test ever amended a
record whose log is a plain section. The detection was written against diff lines, not through the
revision-log reader `check` uses, so the two drifted with nothing comparing them.

## References

- `rust/crates/urzua-cli/src/harness/record.rs`, `amendment_problems` and `amend_finish`.
- The regression test to write: amend a record whose `## Revision log` is a plain (not blockquoted)
  table, which `urzua check` accepts; `amend-finish` must finish it. Planted red first.
- Scheduled for 2026-12-20 or later, under the slowdown (decision 4298).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-18 | Filed `Open`. **Why:** reported by the org orchestrator from Taskmarket on 2026-12-18 (daydreamsai/taskmarket pull request 8579): "'urzua amend-finish' refused to finish an amendment on [taskmarket's ADR 0684] because it only detects revision logs written as blockquotes ... amend-finish should accept whatever check accepts." | **structural** |
> | 2026-12-21 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: code:rust/crates/urzua-cli/src/harness/record.rs#amendment_problems@sha256:5a52592270ae, test:rust/crates/urzua-cli/tests/lifecycle_commands_integration.rs#amend_finishes_a_record_whose_revision_log_is_a_plain_table_under_the_declared_dated_form@sha256:5bb1deab01de, test:rust/crates/urzua-cli/src/harness/record.rs#an_amendment_only_adds@sha256:8383a460550c Reason: the fix and its tests for BUG-299 are the pinned code **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-21 | Filed `Fixed` in the pull request that fixes it. **Why:** `amend-finish` now counts revision-log rows before and after with the reader `check` uses, and reads the dated amendment heading from `section.amendment-dated`, so a plain-table log is accepted; the plain-table test was planted red first. | **structural** |
