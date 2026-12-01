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

AGENTS.md requires a revision row recording a maintainer's decision to quote the maintainer's instruction or cite the PR or review where they gave it ("quotes the maintainer's instruction, or cites the PR or review where they gave it"), because an unquoted "maintainer decision, <date>" cannot be checked later. Before this record, twenty files under `docs/` carried that phrase with a date, and only a reader checks whether a quote or a citation goes with each. The convention is this repository's own, and no rule can express it without a change to the engine. `RFC-53` proposes the rule model; `MILE-381` covers patterns on header fields with the same matcher.

## Done means

- A declared prose rule with a `forbid` pattern reports each match in its scope with the record, line, rule name and matched text. A `require` pattern reports a record in scope whose text has no match. An integration test shows both, and a match inside a code block is not reported.
- An allow context suppresses a `forbid` match it covers. A test shows the same phrase reported with neither a quote nor a PR citation, and not reported with either.
- An invalid pattern, a scope naming an undeclared type or section, or a name a built-in uses is a load error naming it.
- The rule's population reports how many sections it examined, so a scope that matches nothing is not read as a clean pass.
- This repository declares the quoted-decision rule from the Why at `info`, and `urzua check` reports the real count (a change to `.urzua/config.yaml` the maintainer makes).
- `SPEC-2` and `SPEC-3` document the rule and its configuration.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record. **Why:** the maintainer's direction of 2026-12-01, given in the org orchestrator's thread and relayed in its words: "urzua ships a built-in set of prose/format rules (regex or parser based). MADR-lite becomes one built-in rule among them, not a special case." and "A repo can add its own custom rules in config (user-configured regexes), extending the built-ins rather than replacing them." The relay is not the maintainer's own wording. | **structural** |
> | 2026-12-01 | Review fixes: AGENTS.md quoted in full (a PR or review citation also satisfies it), the proposal placed as `RFC-33`'s `pattern` function in the vocabulary `ADR-53` left open, the Y-statement's origin corrected, and the revision row's source stated. | **structural** |
> | 2026-12-01 | The direction's source, in the maintainer's own words, replacing the paraphrase of the first row: the maintainer, relayed verbatim by the org orchestrator on 2026-12-01 from a voice transcript: "we also want Erzua [sic] to support, you know, skill files and also to support pros [sic], right? So pros [sic] rules with regexes and then custom regexes. So MADR Lite is one single regex rule, but we can have other custom rules and you can have user configured custom regexes, right? ... So they can extend. We have a built-in set of regexes or parses [sic], but then they can extend it out with their own." | **structural** |
