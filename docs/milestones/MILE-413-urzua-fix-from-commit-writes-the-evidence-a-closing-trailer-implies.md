---
Stable-Id: 01M9E2T769JY2RNZHWQZ0Y4HP7
Status: Planned
Phase: '1'
Track: status
Implements: —
Blocked-on: —
Depends-on: MILE-412
---
# 413 — urzua fix --from-commit writes the evidence a closing trailer implies

## What

`urzua fix --from-commit <rev>` reads the claim trailers `MILE-412` declares on a commit and, for each record a closing trailer names, adds the code and test locators the commit changed to the record's evidence field and pins them, so `urzua fix --apply` can then compute the status from that evidence.

## Why

The maintainer asked why milestone statuses go stale when the engine is configured, relayed by central on 2026-12-09: "They shouldn't be allowed to go stale. That's what the record engine configuration is for." `status.delivery-agreement` reads only written evidence, so work that lands without anyone writing the evidence leaves the record behind: the missing piece is a claim source, not configuration. This is one of three opt-in features (`MILE-412` a claim source, `MILE-413` evidence from a commit, `MILE-414` a scheduled report); each repository turns them on in its own `.urzua/config.yaml`.

## Done means

- `urzua fix --from-commit <rev>` without `--apply` lists, per record a closing trailer names, the `code:` and `test:` locators it would add (the files the commit changed that the type's evidence field accepts); with `--apply` it adds them and pins them through the same attributed revision row `urzua fix --pin` writes, so no second pinning path exists. `rust/crates/urzua-cli/tests/fix_from_commit_integration.rs` shows both on a fixture commit.
- A record that no closing trailer names is not touched, and a trailer naming a record that does not resolve is reported, not skipped.
- The status is still written only by `urzua fix --apply` from the evidence; `--from-commit` writes evidence and no status, shown by a test.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Planned`. **Why:** decision 2023 (org status page, 2026-12-09), the maintainer's answer: "a: file R1, R2, R3 as MILEs and build them; repos turn them on in config". | **structural** |
