---
Status: InProgress
Stable-Id: 01M1YN835FM8NATNCKA34F6FED
Phase: '1'
Track: governance-process
Implements: ADR-117
Blocked-on: —
Priority: P3
---
# 43 — Write-time reciprocity auto-linking when a record supersedes another

## What

When `urzua new`/`fix` writes a `Supersedes`/`Superseded-by` claim, write the reciprocal pointer on the target record automatically, instead of relying on a human to author both sides and `relation.supersession-reciprocity` to catch it after the fact.

## Why

`relation.supersession-reciprocity` already detects a one-directional supersession claim -- real, useful, but reactive. Auto-linking at write time prevents the defect from ever existing instead of catching it on the next `check` run, the same shift from detect to prevent this project already made for other write paths (`fix`'s gated apply mode, ADR-14's revision log).

## Done means

- `urzua new` and `urzua fix --apply` writing a `Supersedes` or `Superseded-by` claim also write the reciprocal pointer on the target record, with a revision-log row on each. — waived: superseded-by-decision (ADR-117) -- "`MILE-43` is narrowed to the command", and "Left out until someone needs them: [...] `urzua new --supersedes`" (`ADR-117`, Consequences, accepted by the maintainer 2026-12-23)
- `urzua supersede <OLD> --with <NEW>` previews, and with `--apply --reason` writes, the link on both records and OLD's move to its superseded status, with an attributed revision row on each; while NEW is a proposal it writes only NEW. — evidence: code:rust/crates/urzua-core/src/supersede.rs#plan@sha256:ebf791fbc19ffd3ffa3f7461733e37db132346fcdb5d44415f6f5a55f8e70e9b, test:rust/crates/urzua-cli/tests/supersede_integration.rs#whatever_is_missing_is_completed_and_a_second_run_changes_nothing@sha256:cf0dccffba534f334b4d4eb6e70a094b7139a4e8280d68fb2b2db47fb08f1a5b, test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_proposal_is_the_only_record_written_until_it_is_accepted@sha256:a2adfe1d6623ccc33107222bcbc547b9d5187492db8237d556f8b43ee93e0109, test:rust/crates/urzua-cli/tests/supersede_integration.rs#an_apply_needs_a_reason_and_writes_an_attributed_row_on_each_record@sha256:498da0e06242ca73fae35a9f3dc6c64b1fa59256ac8e2b292a148f1e0972e0e2
- A second run is a no-op. — evidence: test:rust/crates/urzua-cli/tests/supersede_integration.rs#whatever_is_missing_is_completed_and_a_second_run_changes_nothing@sha256:cf0dccffba534f334b4d4eb6e70a094b7139a4e8280d68fb2b2db47fb08f1a5b
- A claim whose target cannot be written is refused and reported. — evidence: test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_refused_supersession_says_why_and_writes_nothing@sha256:7f75201a6f47b6103ccaef31ad7d7e1a5ec5f64234bc25aeb66c4fc59e43ea68, test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_write_that_fails_leaves_neither_record_changed@sha256:5a21243359b9ccab92316d6c5f266b31d49541b52d5ddbc92e7b9877a4552d87, test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_gated_move_is_only_its_deciders_to_apply@sha256:92f124b640452fe3b328f3b758037495ec213804c7ea8e9165cd277c8431d7b5
- A fixture shows `relation.supersession-reciprocity` has nothing to report afterwards. — evidence: test:rust/crates/urzua-cli/tests/supersede_integration.rs#whatever_is_missing_is_completed_and_a_second_run_changes_nothing@sha256:cf0dccffba534f334b4d4eb6e70a094b7139a4e8280d68fb2b2db47fb08f1a5b, test:rust/crates/urzua-core/src/supersede.rs#every_state_the_rule_reports_for_two_records_has_a_way_out@sha256:4bf2cfd360674214e6f5f105d76b1f81f9568493bc6496aa1e8e45a00f3bad87
- The behaviour is exercised in urzua's own repository.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 8 locators pinned, 0 file-level, 8 scoped. Evidence: code:rust/crates/urzua-core/src/supersede.rs#plan@sha256:ebf791fbc19f, test:rust/crates/urzua-cli/tests/supersede_integration.rs#whatever_is_missing_is_completed_and_a_second_run_changes_nothing@sha256:cf0dccffba53, test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_proposal_is_the_only_record_written_until_it_is_accepted@sha256:a2adfe1d6623, test:rust/crates/urzua-cli/tests/supersede_integration.rs#an_apply_needs_a_reason_and_writes_an_attributed_row_on_each_record@sha256:498da0e06242, test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_refused_supersession_says_why_and_writes_nothing@sha256:7f75201a6f47, test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_write_that_fails_leaves_neither_record_changed@sha256:5a21243359b9, test:rust/crates/urzua-cli/tests/supersede_integration.rs#a_gated_move_is_only_its_deciders_to_apply@sha256:92f124b64045, test:rust/crates/urzua-core/src/supersede.rs#every_state_the_rule_reports_for_two_records_has_a_way_out@sha256:4bf2cfd36067 Reason: First pins on the command plan and the tests that show each delivered item: completion and a second run, the proposal stage, the revision rows, the refusals, the gates and the failed write **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |

> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. Derived from this record's What and Why; `Status` unchanged. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-12-23 | Narrowed to the command, as `ADR-117` decided: the first item is waived with that decision and an item for `urzua supersede` is added beside it; `Implements` names `ADR-117`. Every item but the last is delivered and `Status` is `InProgress`. What remains: this repository's `.urzua/config.yaml` does not declare `statuses.superseded`, so the command refuses here; the key is the maintainer's to apply, and the last item is met by the first replacement recorded with it. **Why:** the maintainer's decision 4618 (2026-12-22): "Yes, we should add superseded. It absolutely needs to be in there. We need to be able to supersede decisions. I approve that. I ask for it." | **structural** |
