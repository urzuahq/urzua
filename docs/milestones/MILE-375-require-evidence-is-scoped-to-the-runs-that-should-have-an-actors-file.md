---
Stable-Id: 01M8J8JZ27C10GQABK3V87ZS0P
Status: Planned
Phase: '1'
Track: accountability-identity
Blocked-on: —
---
# 375 — require_evidence is scoped to the runs that should have an actors file

## What

A repository can make `diff.decider-required` fail closed when a pull-request run has no actors file, without also failing the runs that never have one: a merge-queue run, a local `urzua check --base` and the pre-commit hook. Which mechanism does it (a flag the gate action passes, an option naming the runs, or something else) is decided when this is built.

## Why

`require_evidence: true` is a rule option in `.urzua/config.yaml`, so it applies to every `--base` run (`rust/crates/urzua-core/src/rules/decider.rs`). With it on:
- a `merge_group` run writes no actors file (it has no pull request number), so every gated pull request fails in the queue after passing its own run;
- a local run errors on a maintainer's own hand-made acceptance.

With it off, an actors API outage in pull-request CI passes a gated change as `info` with a warning. Adopters therefore choose between failing open in CI and failing every run that has no actors file.

The case arose on 2026-11-28 while reviewing the org's setup prompt, where a review suggested recommending `require_evidence: true`. The recommendation given was to leave it the adopter's choice because of these costs. Filing this was approved through the org orchestrator the same day ("Yes, file the milestone ... Planned").

## Done means

- A configuration exists that makes a pull-request run with `--actors` expected but absent report a gated change at the rule's level, while a `merge_group` run and a local `urzua check --base` with no actors file still report it as `info`. Integration tests in `rust/crates/urzua-cli/tests/` show all three runs.
- `docs/reference/ci.md` and SPEC-2's `diff.decider-required` row state which runs fail closed under the new setting and which do not.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-28 | Filed as Planned. | **structural** |
