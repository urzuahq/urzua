---
Stable-Id: 01M992W42W33A8GEFPG279KP8X
Status: Planned
Phase: '2'
Track: governance-process
Blocked-on:
Implements: ADR-110
Priority: P3
---
# 406 — The decision-before-implementation gate reads test back-pointers

## What

Build `ADR-110`'s item 2: `embodiment.back-pointer-decision-accepted` judges a `Verifies: <id>` comment in a file under the test class (`embodiment.back-pointer-resolution`'s `test_paths`) exactly as it judges an `Implements:` one, so a test that cites a `Draft` or `Proposed` decision is reported.

## Why

`ADR-110` (Accepted 2026-12-07) decided that test back-pointers are gated, and its Consequences state the gap: the rule reads `Implements:` only, so until this is built a test may cite an undecided record and merge. Decision 1176 (org status page, 2026-12-07) asked for the ADR that records this.

## Done means

- A `Verifies:` comment in a test-class file that cites a record below its type's `statuses.implementable` is an `embodiment.back-pointer-decision-accepted` finding, and one citing a decided record is not, shown by a planted-violation test observed failing before the change.
- The rule's population counts the `Verifies:` citations it examined, so a test class with none is not read as a clean pass (`SPEC-1`).
- A `Verifies:` citation of an id the record index does not hold is skipped as an `Implements:` one is (`ADR-110` item 4).
- `urzua check docs/` on this repository reports the same findings before and after, or each new finding is fixed or waived in the same pull request.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Planned`, Phase 2 with the rest of the work outside the adopted release plan's Phase 1 list. **Why:** `ADR-110` item 2, accepted by the maintainer on the org status page (task 1237, 2026-12-07), leaves this unbuilt. | **structural** |
