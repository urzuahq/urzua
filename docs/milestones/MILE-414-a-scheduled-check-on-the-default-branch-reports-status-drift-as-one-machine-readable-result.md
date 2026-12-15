---
Stable-Id: 01M9E2T8CQYNGBZSBT1692H6EF
Status: Planned
Phase: '1'
Track: status
Implements: —
Blocked-on: —
Priority: P1
Target: 2026-12-29
---
# 414 — a scheduled check on the default branch reports status drift as one machine-readable result

## What

A repository can run `urzua check` restricted to the status rules on its default branch on a schedule that reports every record whose stated status disagrees with its evidence or its claims, as one JSON result a tool (such as an orchestrator's card) can show without re-deriving anything. The schedule itself is the repository's CI configuration, not the engine's.

## Why

The maintainer asked why milestone statuses go stale when the engine is configured, relayed by central on 2026-12-09: "They shouldn't be allowed to go stale. That's what the record engine configuration is for." `status.delivery-agreement` reads only written evidence, so work that lands without anyone writing the evidence leaves the record behind: the missing piece is a claim source, not configuration. This is one of three opt-in features (`MILE-412` a claim source, `MILE-413` evidence from a commit, `MILE-414` a scheduled report); each repository turns them on in its own `.urzua/config.yaml`.

## Done means

- `urzua check --rules status.delivery-agreement,claim.status-agreement` run on the default branch gives each finding the record, its stated status, its computed status and the command that repairs it as separate JSON fields, not only inside the message, and reports the number of records examined when there is no finding; an integration test in `rust/crates/urzua-cli/tests/status_drift_report_integration.rs` reads those fields from a fixture corpus with one drifted milestone.
- `docs/reference/ci.md` shows a scheduled workflow running that command, as an example a repository may copy; the engine ships no schedule of its own.
- This repository runs it on a schedule from a file under `.github/workflows/`, and a scheduled run on `main` logs the report with its examined count. That workflow is a protected path, so the maintainer adds it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Planned`. **Why:** decision 2023 (org status page, 2026-12-09), the maintainer's answer: "a: file R1, R2, R3 as MILEs and build them; repos turn them on in config". | **structural** |
