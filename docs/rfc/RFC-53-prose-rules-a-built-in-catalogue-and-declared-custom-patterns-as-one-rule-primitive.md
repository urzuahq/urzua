---
Stable-Id: 01M8RC7BRGN182NVN6HF839E3R
Status: Draft
Date: 2026-12-01
Author: beauwilliams
Supersedes / Superseded-by:
---
# 53 — Prose rules: a built-in catalogue and declared custom patterns, as one rule primitive

## Summary

Add `RFC-33`'s `pattern` function to the rule vocabulary `ADR-53` left open, applied to the section text the document model extracts: a named rule, scoped to record types and sections, that requires or forbids a pattern. urzua ships a catalogue of named built-in prose rules. The Y-statement shape becomes one entry in it rather than a special case of `sections`. It is the decision sentence this repository's MADR-lite structure uses (`RFC-1`). A repository can add its own rules in configuration, as declared regular expressions, and they extend the catalogue without replacing it. Prose rules are never on by default. Each runs only when a repository names it, as `ADR-53` decided for every policy.

## Motivation

- **This repository states a prose rule it cannot check.** AGENTS.md: a row recording a maintainer's decision "quotes the maintainer's instruction, or cites the PR or review where they gave it", because an unquoted "maintainer decision, <date>" cannot be checked later. Before this record, twenty files under `docs/` carried that phrase followed by a date. Only a reader checks whether each one has a quote or a citation. A declared pattern could check this on every run: forbid the phrase unless a quote or a PR citation goes with it.
- **Prose readers exist, each wired on its own.** Each of these reads text with its own matcher and its own configuration key:
  - the `y-statement` and `table-min-rows` section shapes (`RFC-17`);
  - the closing verbs of `claim.status-agreement`;
  - the placeholder words of `field.quality`, and the `{pattern: …}` entries of `statuses.pending` that `field.pending` reads (`MILE-162`).

  `MILE-233` moved their vocabularies into configuration one by one. Nothing lets a repository declare a new one without changing the engine. `SPEC-1` counts that as failure: a team keeps a script beside urzua for every prose convention urzua cannot express.
- **Public precedent.** Prose linters such as Vale and markdownlint ship built-in rules and let a project add its own patterns. Neither reads a record's type, status or sections, so neither can scope a rule to "the Decision section of an accepted ADR".

## Proposal

1. **One function, over the document model.**
   - `RFC-33` proposed `pattern` (`match`, `not_match`) among its functions, and `ADR-53` left the vocabulary open: "Growth is one named function at a time." This RFC proposes adding `pattern` for section text.
   - A prose rule has a name, a selector (record types, and optionally sections and statuses), `require` or `forbid`, and optional allow contexts for a forbid.
   - It runs over the section text the shared parser extracts, never over raw text, as `RFC-33` requires. This RFC also proposes excluding fenced code blocks from matching.
   - A finding names the rule, the record, the line and the matched text.
2. **Custom rules in configuration.**
   - A repository declares its own prose rules as regular expressions under one configuration key.
   - An invalid pattern, or a selector naming an undeclared type or section, is a load error.
   - A custom rule cannot reuse a built-in's name, so it extends the catalogue and never shadows an entry.
   - This is a declared pattern, not the scripting escape hatch `ADR-53` rules out.
3. **A built-in catalogue.**
   - urzua ships named prose rules, based on regular expressions or the parser.
   - The Y-statement shape is the first entry and keeps its configurable `phrases`. `table-min-rows` is the second.
   - Built-ins are listed by `urzua rules`, and each runs only when named.
4. **Field patterns share the matcher.** `MILE-381`'s per-field `pattern`, `forbid_pattern` and `max_length`, and `MILE-162`'s pending patterns, use the same pattern engine and the same load-time validation. A pattern then means one thing everywhere.

## Open questions

- **Naming a format.** `RFC-34` (Draft) proposes that a format composition such as MADR is never named in the binary, and that it arrives as an `init` preset instead. A built-in named after a format would contradict that.
  - Option 1: the catalogue names shapes generically (`y-statement`), and a MADR-lite preset composes them.
  - Option 2: `RFC-34` is narrowed to allow named, off-by-default format rules.

  The maintainer decides.
- **Shipping judging rules.** `RFC-34` also proposes that "a policy may never ship", and that a named shape may never declare that something must be there. A catalogue of judging rules that run only when named is compatible with `ADR-53`'s "every policy is opt-in", but it stretches `RFC-34`'s wording. Does `RFC-34` need narrowing for this too?
- **Regex dialect.** One option is the Rust `regex` crate's syntax, which runs in linear time and has no backreferences; the other is something richer. Linear time keeps a hostile pattern from stalling `check`.
- **Shape and prose rule.** Either `sections.required[].shape` is re-expressed as a prose rule, with the shape key kept as a short form, or the two stay separate keys over one engine.
- **Severity.** A custom rule takes its level from `rules:`, like any other rule. Should it be allowed `error`?

## Non-goals

- Judging what prose means. A pattern checks presence and shape, never content-scope correctness (`SPEC-1`).
- Natural-language style rules such as passive voice or readability scores, unless a real case here asks for one.
- Running prose rules over files that are not records.

## References

- `RFC-33` (Accepted): rules as a selector, a named function and a level, including `pattern`.
- `ADR-53` (Accepted): every policy is opt-in, and the function vocabulary is left open.
- `RFC-34` (Draft): shape may ship, policy must be declared.
- `RFC-17` (Draft): composable section content checks, and the shared section parser.
- `RFC-1`: the Y-statement/MADR-lite structure.
- `MILE-162`, `MILE-233`, `MILE-381`, `RFC-52`.
- Vale (vale.sh) and markdownlint, as public precedent.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record. **Why:** the maintainer's direction of 2026-12-01, given in the org orchestrator's thread and relayed in its words: "urzua ships a built-in set of prose/format rules (regex or parser based). MADR-lite becomes one built-in rule among them, not a special case." and "A repo can add its own custom rules in config (user-configured regexes), extending the built-ins rather than replacing them." The relay is not the maintainer's own wording. | **structural** |
> | 2026-12-01 | Review fixes: AGENTS.md quoted in full (a PR or review citation also satisfies it), the proposal placed as `RFC-33`'s `pattern` function in the vocabulary `ADR-53` left open, the Y-statement's origin corrected, and the revision row's source stated. | **structural** |
> | 2026-12-01 | The direction's source, in the maintainer's own words, replacing the paraphrase of the first row: the maintainer, relayed verbatim by the org orchestrator on 2026-12-01 from a voice transcript: "we also want Erzua [sic] to support, you know, skill files and also to support pros [sic], right? So pros [sic] rules with regexes and then custom regexes. So MADR Lite is one single regex rule, but we can have other custom rules and you can have user configured custom regexes, right? ... So they can extend. We have a built-in set of regexes or parses [sic], but then they can extend it out with their own." | **structural** |
