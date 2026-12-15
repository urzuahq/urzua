---
Stable-Id: 01M8RC7CZAS9WKMX7SWSQR5W62
Status: Planned
Phase: '1'
Track: section-checks
Blocked-on: RFC-53 -- the direction is set (decision 837); the rule model awaits the RFC's acceptance
Priority: P2
---
# 384 — A repository declares its own prose patterns over a record's body, required or forbidden, by type and section

## What

A repository declares its own prose rules in `.urzua/config.yaml`: a name, a scope (record types, and optionally sections and statuses), and a regular expression that the scoped text must match, or must not match outside declared allow contexts, or a structural selector in YAML (`inside`, `has`, `follows`, `precedes`, `count`). They run like any other rule. comrak builds the tree they run over, and the section parser becomes a view over it (`RFC-53` items 5 and 6).

## Why

AGENTS.md requires a revision row recording a maintainer's decision to quote the maintainer's instruction or cite the PR or review where they gave it ("quotes the maintainer's instruction, or cites the PR or review where they gave it"), because an unquoted "maintainer decision, <date>" cannot be checked later. Before this record, twenty files under `docs/` carried that phrase with a date, and only a reader checks whether a quote or a citation goes with each. The convention is this repository's own, and no rule can express it without a change to the engine. `RFC-53` proposes the rule model; `MILE-381` covers patterns on header fields with the same matcher.

## Done means

- A declared prose rule with a `forbid` pattern reports each match in its scope with the record, line, rule name and matched text. A `require` pattern reports a record in scope whose text has no match. An integration test shows both, and a match inside a code block is not reported.
- A structural rule requiring a table with at least N rows inside a named section reports a record whose table is shorter or missing, and an integration test shows both.
- The section parser runs as a view over the comrak tree, and every existing section rule's test passes unchanged, or each difference is listed in the PR and accepted by the maintainer in its review.
- Two prose rules on one record both report, and declaring them in the other order changes nothing.
- A `require` and a `forbid` of the same pattern on the same selector is a load error naming both rules.
- An allow context suppresses a `forbid` match it covers. A test shows the same phrase reported with neither a quote nor a PR citation, and not reported with either.
- An invalid pattern, a scope naming an undeclared type or section, or a name a built-in uses is a load error naming it.
- The rule's population reports how many sections or nodes it examined, so a scope that matches nothing is not read as a clean pass.
- This repository declares the quoted-decision rule from the Why at `info`, and `urzua check` reports the real count (a change to `.urzua/config.yaml` the maintainer makes).
- `SPEC-2` and `SPEC-3` document the rule and its configuration.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record. **Why:** the maintainer's direction of 2026-12-01, given in the org orchestrator's thread and relayed in its words: "urzua ships a built-in set of prose/format rules (regex or parser based). MADR-lite becomes one built-in rule among them, not a special case." and "A repo can add its own custom rules in config (user-configured regexes), extending the built-ins rather than replacing them." The relay is not the maintainer's own wording. | **structural** |
> | 2026-12-01 | Review fixes: AGENTS.md quoted in full (a PR or review citation also satisfies it), the proposal placed as `RFC-33`'s `pattern` function in the vocabulary `ADR-53` left open, the Y-statement's origin corrected, and the revision row's source stated. | **structural** |
> | 2026-12-01 | The direction's source, in the maintainer's own words, replacing the paraphrase of the first row: the maintainer, relayed verbatim by the org orchestrator on 2026-12-01 from a voice transcript: "we also want Erzua [sic] to support, you know, skill files and also to support pros [sic], right? So pros [sic] rules with regexes and then custom regexes. So MADR Lite is one single regex rule, but we can have other custom rules and you can have user configured custom regexes, right? ... So they can extend. We have a built-in set of regexes or parses [sic], but then they can extend it out with their own." | **structural** |
> | 2026-12-02 | What and Done means updated to the decided direction: structural selectors beside regex, the comrak tree with the section parser as a view, independent order-free rules, and a require/forbid conflict as a load error. **Why:** the maintainer's direction, decision 837 in the org orchestrator's thread, 2026-12-02, relayed verbatim: "Yep, cool. Let's do it. I'm happy with your two standards recommendation. And yeah, we can have ready-made rules of the same pieces, and then they can be composed together, right. Like, what if you want to use multiple rules in a document? How would that all work?" The orchestrator relayed the decision's content in its own words; `RFC-53` records it. | **substantive** |
