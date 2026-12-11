---
Stable-Id: 01M9DCPZ6CFYKQ9TD364FVRGMQ
Status: Accepted
Date: 2026-12-09
Accepted-on: 2026-12-10
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
---
# 113 — A fixed bug's test is its cited evidence, and the bug coverage gate is urzua rules

## Context

The bug coverage gate (`SPEC-4`, "Bug coverage gate"; `MILE-101`) is a hand-written Rust test, `rust/crates/urzua-cli/tests/acceptance_bug_gate.rs` with `acceptance/bug_gate.rs`, added in pull request 511 with no review and no decision record. It reads the bug records and YAML lists beside the acceptance corpus: a Fixed bug passes when an acceptance case tags it, when it sits in one of four gap lists (`bug-gaps-a.yaml` to `-d.yaml`, 129 entries, held under `bug-gap-ceilings.tsv`), or when `bug-ledger.yaml` (59 entries) gives a reason no case can show it. The lists may only shrink against the merge base unless the pull request carries the `bug-lists-grow` label. None of it uses urzua's own record rules, though the engine already holds most of it: a Fixed bug cites its test in `Realized-by`, pinned, so an edited or deleted test is drift (`ADR-84`), `status.delivery-agreement` fails a Fixed bug whose evidence does not compute, and a permanent waiver with a `Category` records why a fix cannot be tested (`ADR-86`). On 2026-12-09, of 217 Fixed bugs, 193 cite a `test:` locator, 17 are named in a waiver, and 7 cite code only (`BUG-27`, `BUG-28`, `BUG-33`, `BUG-34`, `BUG-35`, `BUG-222`, `BUG-223`), because the bug type's `delivered_tiers` include `Implemented`. `MILE-405` (pull request 764) made an evidence category declarable under `embodiment.tiers`.

The maintainer asked, relayed by central on 2026-12-09: "This bug gate, who actually approved this? ... it's not even using Urzoa to do it like it's as it was a record engine. So, can we query the record engine to say for each bug that there's like? Uh, an Associated test or something."

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A: keep the hand-written gate | Works today | A second checker beside the engine, the coexistence `SPEC-1` calls failure; its lists and label carry no decision or review |
| B: a Fixed bug needs any test as evidence | Configuration only | Drops the end-to-end property the gate holds: a unit test can pass while `urzua check` over a corpus still misreports |
| C: a Fixed bug's evidence is an acceptance case, cited and pinned; exceptions are waivers; a new waiver needs the maintainer | The engine judges its own backlog; every exception is a record with a reason and a decider | A migration of 59 ledger and 129 gap entries into waivers; the gated-creation check may need engine work |

## Decision

*In the context of a bug coverage gate written as bespoke test code beside the engine it governs, facing a backlog the record engine could already judge, we decided option C, to make urzua's own rules the gate, accepting a one-time migration of the gap and ledger lists into waivers.* Decision 1930 (2026-12-09), the maintainer relayed by central: "Yeah, exactly. We just have we just use Earth. This is, like, super weird. Yeah, and we should be dog fooding as much as possible. So, I approve all this."

1. **Evidence.** This repository declares an `acceptance` evidence category under `embodiment.tiers` (`MILE-405`), and the bug type is delivered only at that tier: a Fixed bug cites an acceptance case file (`acceptance:rust/crates/urzua-cli/tests/acceptance/corpora/<corpus>/expectations/<case>.yaml`), pinned. `embodiment.locator-exists` checks the case exists and a pin checks it is unchanged. The case's own tag of the bug is no longer read: the bug-to-case link is the checked edge.
2. **Exceptions.** A ledger entry (a fix no corpus run can show) becomes a permanent waiver of `status.delivery-agreement` with a `Category` (`ADR-86`) and its reason; a gap entry (a case not yet written) becomes a waiver with an `Expires`, so the debt shrinks by date, not by a list ceiling.
3. **Shrink-only.** A new waiver of `status.delivery-agreement` on a bug is a gated act: `authority.gates` names the maintainer, so `diff.decider-required` fails it until the maintainer approves at the head. This replaces the list ceilings and the `bug-lists-grow` label.
4. **Removal.** `acceptance_bug_gate.rs`, `acceptance/bug_gate.rs`, `bug-ledger.yaml`, `bug-gaps-*.yaml` and `bug-gap-ceilings.tsv` are deleted in the change that lands 1 to 3, and `SPEC-4`'s "Bug coverage gate" is rewritten to describe the rules.

## Amendment (2026-12-11): item 3 gates any waiver added or changed to match

Decision item 3 says "a new waiver of `status.delivery-agreement` on a bug is a gated act". `MILE-409` part 1 (pull request 830) delivered a wider scope, and the maintainer approved it on 2026-12-10: "Yes to all recommendations." Item 3 is broadened accordingly: the gate covers a waiver of `status.delivery-agreement` on a bug that is added, edited or renamed so that it matches the gate, and one that is changed while it matches. Deleting a waiver is not gated, because the finding it waived is reported again.

The Decision text above is unchanged. The option C row in the options table and the `MILE-409` note in the Consequences repeat the "new waiver" wording; both are read with this amendment.

## Reversibility

Moderate. The gate's lists can be regenerated from the waivers, and the configuration is a few keys. Reverting after bugs cite cases leaves those citations as ordinary evidence.

## Consequences

- urzua's own `check` is the bug gate; nothing beside it reads the bug records.
- Every exception is a record with a reason and a decider, reviewable like any waiver; the `bug-lists-grow` label goes.
- The 7 code-only Fixed bugs, and every bug whose test is not an acceptance case, need a case or a waiver before the bug type's tier changes, or the change is red.
- If `diff.decider-required` does not treat a newly created waiver as a gated move, point 3 needs engine work first, planned in `MILE-409`.
- The `.urzua/config.yaml` change is a protected path and lands by the maintainer's Apply.

## References

- `SPEC-1` (replacement, not coexistence), `SPEC-4` (the bug coverage gate), `MILE-101`.
- `ADR-84` (evidence), `ADR-86` (permanent waivers), `ADR-89` and `SPEC-3` (authority), `MILE-405` and `ADR-111` (declared evidence categories).
- `MILE-409`, which builds this.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Proposed`. **Why:** decision 1930 (2026-12-09), the maintainer relayed by central: "So, I approve all this", approving the proposal sent as report 1929; acceptance of this record is the maintainer's. | **structural** |
> | 2026-12-11 | Amendment added: item 3's "a new waiver" is broadened to a waiver added, edited or renamed to match the gate, or changed while it matches; deletion is not gated. **Why:** `MILE-409` part 1 (pull request 830) delivered that scope, approved by the maintainer on 2026-12-10: "Yes to all recommendations." The Decision and `Status` are unchanged. | **structural** |
