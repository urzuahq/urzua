---
Stable-Id: 01M8RC7BRGN182NVN6HF839E3R
Status: Draft
Date: 2026-12-01
Author: beauwilliams
Supersedes / Superseded-by:
---
# 53 — Prose rules: a built-in catalogue and declared custom patterns, as one rule primitive

## Summary

Make prose rules one rule primitive: a named check over a record's body text, scoped to record types and sections, that requires or forbids a pattern. urzua ships a catalogue of named built-in prose rules, and the Y-statement shape (the decision sentence of MADR's short form) becomes one entry in it rather than a special case. A repository can add its own rules in configuration, as declared regular expressions, and they extend the catalogue rather than replacing it. Every rule, built-in or custom, runs only when the repository names it (`MILE-80`).

## Motivation

- **This repository writes a prose rule it cannot check.** AGENTS.md says a revision row that records a maintainer's decision "quotes the maintainer's instruction", and that an unquoted "maintainer decision, <date>" cannot be checked later. Twenty files under `docs/` carry the phrase "maintainer decision, 20…". Whether each is followed by a quote is something only a reader checks today. A declared pattern, forbidden unless a quote follows, would check it on every run.
- **Prose readers exist, each wired on its own.** The `y-statement` and `table-min-rows` section shapes (`RFC-17`), the closing verbs of `claim.status-agreement`, and the placeholder words of `field.quality` each read body or field text with their own matcher and their own configuration key. `MILE-233` moved their vocabularies into configuration one by one. Nothing lets a repository declare a new one without a change to the engine, which is the coexistence `SPEC-1` counts as failure: a team keeps a script beside urzua for every prose convention urzua cannot express.
- **Public precedent.** Prose linters such as Vale and markdownlint ship built-in rules and let a project add its own patterns. Neither reads a record's type, status or sections, so neither can scope a rule to "the Decision section of an accepted ADR".

## Proposal

1. **One primitive.** A prose rule has a name, a scope (record types, optionally sections, optionally statuses), and a check: a pattern that must match (`require`) or must not (`forbid`), with optional allow contexts for a forbid. Patterns run over the section text the shared section parser extracts, never over raw text, and code blocks are excluded (`RFC-17` section 1). A finding names the rule, the record, the line and the matched text.
2. **Custom rules in configuration.** A repository declares its own prose rules as regular expressions under one configuration key. An invalid pattern, or a scope naming an undeclared type or section, is a load error. A custom rule cannot reuse a built-in's name, so the catalogue is extended and never shadowed.
3. **A built-in catalogue.** urzua ships named prose rules that are regex- or parser-based. The Y-statement shape is the first entry, keeping its configurable `phrases`. `table-min-rows` is the second. Built-ins appear in `urzua rules`, and each runs only when a repository names it.
4. **Field patterns share the matcher.** `MILE-381`'s per-field `pattern`, `forbid_pattern` and `max_length` use the same pattern engine and the same load-time validation, so a pattern means one thing everywhere.

## Open questions

- **Naming a format.** `RFC-34` (Draft) proposes that a format composition such as MADR is never named in the binary and arrives as an `init` preset instead. A built-in named after MADR's short form would contradict it. Either the catalogue names shapes generically (`y-statement`) and a MADR-lite preset composes them, or `RFC-34` is narrowed to allow named, off-by-default format rules. The maintainer decides this.
- **Regex dialect.** Use the Rust `regex` crate's syntax (linear time, no backreferences) or something richer. Linear time keeps a hostile pattern from stalling `check`.
- **Shape and prose rule.** Is `sections.required[].shape` re-expressed as a prose rule, keeping the shape key as a short form, or do the two stay separate keys over one engine?
- **Severity.** A custom rule takes its level from `rules:` like any other, so the gate and `fail_on` need nothing new. Should a custom rule be allowed `error`?

## Non-goals

- Judging what prose means. A pattern checks presence and shape, never content-scope correctness (`SPEC-1`).
- Natural-language style rules (passive voice, readability scores), unless a real case here asks for one.
- Running prose rules over files that are not records.

## References

- `RFC-33` (Accepted): the engine ships primitives, and a repository's governance is a configuration of them.
- `RFC-34` (Draft): shape may ship, policy must be declared.
- `RFC-17` (Draft): composable section content checks, the origin of `y-statement`.
- `MILE-233`, `MILE-381`, `MILE-80`, `RFC-52`.
- Vale (vale.sh) and markdownlint, as public precedent.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record. **Why:** the maintainer on 2026-12-01, relayed through the org orchestrator, set prose rules as a direction: urzua ships built-in prose rules, MADR-lite among them, and a repository adds its own regexes in configuration, extending the built-ins. | **structural** |
