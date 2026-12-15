---
Stable-Id: 01M9DCQ0JGGRGE607SMRRWW54T
Status: Planned
Phase: '1'
Track: engine-extensibility
Implements: ADR-113
Priority: P1
Target: 2026-12-24
---
# 409 — Replace the hand-written bug coverage gate with urzua record rules

## What

Replace the hand-written bug coverage gate (`acceptance_bug_gate.rs`) with urzua's own rules, as `ADR-113` decides: Fixed bugs cite their acceptance case as pinned `acceptance:` evidence, exceptions are waivers, and a new bug waiver needs the maintainer's approval.

## Why

Decision 1930 (2026-12-09), the maintainer relayed by central: "we should be dog fooding as much as possible. So, I approve all this". The gate is a second checker beside the engine, built with no decision record (`ADR-113`, Context).

## Done means

- `.urzua/config.yaml` declares an `acceptance` evidence category under `embodiment.tiers`, and the bug type's `delivered_tiers` name only its tier, so `urzua check docs/` reports a Fixed bug that cites no acceptance case and has no waiver as a `status.delivery-agreement` finding; shown by a planted bug in a fixture.
- Every Fixed bug that an acceptance case tagged on 2026-12-09 cites that case in `Realized-by`, pinned with `urzua fix --pin`.
- Each `bug-ledger.yaml` entry is a permanent waiver of `status.delivery-agreement` with a `Category` and the ledger's reason; each gap-list entry is a waiver with an `Expires`; the 7 code-only Fixed bugs named in `ADR-113` get a case or a waiver.
- A pull request that adds a waiver of `status.delivery-agreement` on a bug fails `diff.decider-required` until the maintainer approves at its head, shown by a test that adds one; where the engine does not yet treat a new record as a gated move, that capability is built first, with its own test.
- `acceptance_bug_gate.rs`, `acceptance/bug_gate.rs`, `bug-ledger.yaml`, `bug-gaps-*.yaml`, `bug-gap-ceilings.tsv` and the `bug-lists-grow` label's use in the workflow are removed, and `SPEC-4`'s "Bug coverage gate" describes the rules; `urzua check docs/` is not blocking on the result.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Planned`. **Why:** decision 1930 (2026-12-09), the maintainer relayed by central: "So, I approve all this"; `ADR-113` records the decision. | **structural** |
> | 2026-12-10 | Partly delivered: the engine capability of the fourth item (a creation gate, `{type, created, by}` in `authority.gates`, read by `diff.decider-required`), with its own test. Remaining: the `acceptance` evidence tier and the bug type's `delivered_tiers`, the acceptance-case citations, the ledger and gap waivers, the creation gate for bug waivers in `.urzua/config.yaml`, and removing the hand-written gate and its lists. **Why:** `ADR-113`'s Consequences: where `diff.decider-required` does not treat a new waiver as a gated move, that engine work comes first. | **structural** |
> | 2026-12-10 | Review round on the part-one pull request: the creation gate also gates a waiver edited in place, or renamed by `Stable-Id`, so that it newly matches, reads every spelling of a field name the waiver loader could read, and notes how many records it examined. Open question, awaiting the maintainer's decision: whether an edit to a waiver that already matched at the merge base (extending its `Expires`, for one) is gated too; it is not gated today. The remaining items are as in the row above. **Why:** review findings on the pull request; the open question is a policy choice `ADR-113` does not settle. | **structural** |
> | 2026-12-10 | The open question in the row above is decided: every change to a waiver whose head copy matches the creation gate is gated, an edit of one that already matched included (extending its `Expires`, rewording its `Reason`); deleting one is not gated, since that brings the finding back. The part-one pull request builds it. The remaining items are as in the second row. **Why:** the maintainer, 2026-12-10, relayed by the central session, answering the recommendation to gate edits to existing bug waivers: "Yes to all recommendations". | **structural** |
> | 2026-12-10 | `Blocked-on: ADR-113` removed: the maintainer accepted `ADR-113` in a71af2c, so nothing blocks the work. | **structural** |
