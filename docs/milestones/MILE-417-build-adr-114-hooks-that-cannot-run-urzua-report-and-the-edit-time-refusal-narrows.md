---
Stable-Id: 01M9EBHWCKSAFFHEPJ41DDEN3T
Status: Planned
Phase: '1'
Track: harness
Implements: ADR-114
Blocked-on: —
---
# 417 — Build ADR-114: hooks that cannot run urzua report, and the edit-time refusal narrows

## What

The hooks and guardrails behave as `ADR-114` decides. A git hook or the editor hook that cannot get a
verdict from urzua prints the `not-run` report and lets the action happen. `protected-paths` allows an
unjudged edit with a report. The edit-time refusal covers only the paths that disable noticing, and
every other protected path is reported after the edit. The documentation says which acts are refused
and which are only reported.

## Why

The maintainer accepted `ADR-114` on 2026-12-09 (status page task 2348), deciding accepted `RFC-56`.
Its Consequences name this work: the `.git-hooks` scripts and `.urzua/config.yaml` change (protected
paths, so Apply cards), and `docs/reference/agent-harness.md`, `docs/reference/ci.md`, `SPEC-19` and
`AGENTS.md`'s accepted-risk list are rewritten to say what is refused and what is only reported.
Declaring `cannot_run: report` in `describe` is `MILE-370`'s, since it waits on the contract's RFC-9.

## Done means

- With urzua not on `PATH`, `pre-commit`, `pre-push` and the hooks `urzua hooks install` writes print the contract's `not-run` report and exit 0, and the editor hook's fallback lets the edit through with that report; integration tests in `rust/crates/urzua-cli/tests/` show each.
- A configuration can name the protected paths refused at edit time separately from those only reported after the edit, and an edit to a reported-only path through `urzua harness run edit` is allowed and appears in the post-command report; an integration test shows both kinds of path.
- This repository's `.urzua/config.yaml` sets `protected-paths` to `on_unjudged: allow` and refuses at edit time only `.github`, `.urzua/config.yaml`, the override log and the harness lock and cache, and its `.git-hooks` scripts report instead of blocking; both are maintainer Apply cards.
- `docs/reference/agent-harness.md`, `docs/reference/ci.md` and `SPEC-19` state which acts are refused and which are reported, each spec with a revision row, and `AGENTS.md`'s accepted-risk list matches (a maintainer Apply card).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Planned`. **Why:** `ADR-114`, accepted by the maintainer on 2026-12-09 (status page task 2348), names this work in its Consequences. | **structural** |
