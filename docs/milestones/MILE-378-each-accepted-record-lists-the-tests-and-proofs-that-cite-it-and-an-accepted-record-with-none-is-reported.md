---
Stable-Id: 01M8M0QB97QV7JXE2A0YHC81QS
Status: Planned
Phase: '1'
Track: embodiment-model
Implements: RFC-5
Blocked-on: —
---
# 378 — Each accepted record lists the tests and proofs that cite it, and an accepted record with none is reported

## What

The reverse of `Realized-by`: for each accepted decision record (an ADR, RFC or spec at a status its type declares), urzua reports which tests or proofs cite it, and reports an accepted record that none cites.

- `urzua explain <record-id>` and `urzua export` list `evidenced_by` per record: its own `Realized-by` locators at the declared evidence tiers, and every `Verifies:` back-pointer under `test_paths` that names it, each with path, line and tier.
- A rule, `evidence.accepted-uncited`, off by default. Its population unit is the record. The eligible records are those whose type and status the configuration names, and each is examined. It reports one finding per eligible record with no citing evidence at the tiers the configuration lists. Types, statuses and tiers are all declared; none is fixed in the engine.

Current choices, which the maintainer may change (relayed through the org orchestrator on 2026-11-29, decision 296: "name it evidence.accepted-uncited, off by default; this repo declares it at info; RFCs are out of this repo's population (an accepted RFC defers to its ADR); no proof tier until a repo has proofs"):
- this repository declares the rule at `info`, over accepted ADRs and shipped specs;
- RFCs are not in this repository's population;
- no `proof` tier is declared until a repository has proofs.

## Why

The maintainer chose this as one of the first verification steps on the status page on 2026-11-29 (decision 296), with the record reading confirmed the same day.

Today the reverse direction is half built. A `Verifies: ADR-12` comment in a test file is test-tier evidence (`embodiment.back-pointer-resolution`), and 31 distinct records are cited that way. But back-pointers are only folded into a record's computed tier: `urzua graph`, `export` and `explain` do not list them, so nothing answers "which tests cite ADR-12". No rule reports an accepted decision with no test evidence either, because `status.delivery-agreement` judges milestones and bugs, not decisions. As a baseline by stated `Embodiment`, 71 of this repository's 100 accepted ADRs state a tier below Verified or none at all, which is why the rule starts at `info`.

## Done means

- `urzua explain` on an accepted record lists the tests that cite it, from `Realized-by` and from `Verifies:` comments. An integration test in `rust/crates/urzua-cli/tests/` covers a record cited only through `Realized-by`, only through a `Verifies:` comment, both, and neither.
- With `evidence.accepted-uncited` declared, a fixture's accepted record with no citing test is reported with the record as its location, and one cited only by a `Verifies:` comment is not. The report's population shows eligible against examined, so a declaration that matches no record is not read as a clean pass.
- `urzua export` carries `evidenced_by` per record, and the export schema documents it.
- This repository's `.urzua/config.yaml` declares the rule at `info` over accepted ADRs and shipped specs, and `urzua check` on this repository reports the real count.
- SPEC-2's rule table and SPEC-3 document the rule and its options.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-29 | Filed as Planned. | **structural** |
