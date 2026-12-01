---
Stable-Id: 01M8RC7CZAS9WKMX7SWSQR5W62
Status: Planned
Phase: '1'
Track: section-checks
Blocked-on: RFC-53 -- the rule model is decided there
---
# 384 — A repository declares its own prose patterns over a record's body, required or forbidden, by type and section

## What

A repository declares its own prose rules in `.urzua/config.yaml`: a name, a scope (record types, and optionally sections and statuses), and a regular expression that a section's text must match, or must not match outside declared allow contexts. They run like any other rule.

## Why

AGENTS.md requires that a revision row recording a maintainer's decision quote the instruction, because an unquoted "maintainer decision, <date>" cannot be checked later. Twenty files under `docs/` carry that phrase, and nothing but a reader checks whether a quote follows. The convention is this repository's own, and no rule can express it without a change to the engine. `RFC-53` proposes the rule model.

## Done means

- A declared prose rule with a `forbid` pattern reports each match in its scope with the record, line, rule name and matched text. A `require` pattern reports a record in scope whose text has no match. An integration test shows both, and a match inside a code block is not reported.
- An allow context suppresses a `forbid` match it covers, shown by a test where the same phrase is reported without a quote and not reported with one.
- An invalid pattern, a scope naming an undeclared type or section, or a name a built-in uses is a load error naming it.
- The rule's population reports how many sections it examined, so a scope that matches nothing is not read as a clean pass.
- This repository declares the quoted-decision rule from the Why at `info`, and `urzua check` reports the real count (a change to `.urzua/config.yaml` the maintainer makes).
- `SPEC-2` and `SPEC-3` document the rule and its configuration.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record. **Why:** the maintainer on 2026-12-01, relayed through the org orchestrator, set prose rules as a direction: urzua ships built-in prose rules, MADR-lite among them, and a repository adds its own regexes in configuration, extending the built-ins. | **structural** |
