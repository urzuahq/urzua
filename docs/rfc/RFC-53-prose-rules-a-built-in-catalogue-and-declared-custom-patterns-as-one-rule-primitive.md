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
   - **Option: structural rules beside regex.** A custom rule may instead be a structural rule over a parsed Markdown tree, so it can name structure a regex cannot see reliably: a table and its rows, a list and its items, a heading and its level, a fenced code block and its language. Which parser, and how a rule selects nodes, is the open question "Regex only, or structural rules over a parsed tree too"; this RFC does not choose.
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
- **Regex only, or structural rules over a parsed tree too, for custom rules.** The maintainer asked, 2026-12-02: "So the pros [sic] rules might use rajx [sic, regex]. But what about Pros [sic] where the parser like tree Setter [sic] still?" then "Treesitter", then "Or some parser, or a custom parser". Facts every candidate meets:
  - urzua parses Markdown with its own section parser (`urzua-core/src/section.rs`) and no Markdown library. It counts only ATX headings and skips fenced code blocks and HTML comments.
  - The release build is pure Rust: the YAML (`ADR-17`) and ULID (`ADR-21`) choices avoided C dependencies so as not to add cross-compilation risk (`ADR-13`).
  - garita's judge (garita RFC-13) calls `urzua check --stdin-path` per edit. garita accepted a 2.5 s p95 for urzua for now, under a 3 s session timeout (garita's reply to urzua's RFC-13 answers, 2026-12-01), and `MILE-398` brings it under 1.5 s; urzua measured 1.93 s on 2026-12-01. If a tree were built only for records whose type names a structural rule, and reused by every rule on that record, it would add nothing to repositories that declare none.
  - A second parser can disagree with the section parser on where a section starts (a setext heading, or a `##` line inside an HTML block). Either a structural rule's matches are mapped back to the sections the section parser found, with any disagreement reported, or the new parser replaces the section parser, a larger change for every rule built on it.

  The candidates:
  1. *Tree-sitter queries.* A rule is a tree-sitter query, an existing query language with captures and predicates. The runtime and the Markdown grammars are C compiled at build time, so a C toolchain enters the release build against `ADR-17`/`ADR-21`. A query compiles against the grammar at load, so a bad node name is a load error. Binary size and per-record cost are not measured.
  2. *An existing Rust Markdown parser with a small declared selector.* pulldown-cmark or comrak, both pure Rust, parse CommonMark into events or a tree, and both parse GFM tables (pulldown-cmark behind an option), and urzua defines a small selector (node kind, an optional parent or section, a text pattern, a count) that is validated at load like any other declaration. No C toolchain. The selector is a vocabulary urzua designs and maintains, so it grows one named function at a time as `ADR-53` requires. Binary size and per-record cost are not measured.
  3. *Extending urzua's own section parser.* Teach `section.rs` tables, lists and code blocks, with the same small selector. No dependency and no disagreement between two parsers. urzua then maintains a partial Markdown parser, and every construct it does not model (setext headings, HTML blocks, nested containers) is a known gap a rule cannot see.
  4. *A repository's own parser, as a declared external command returning JSON.* The repository names a command; urzua runs it on a record and reads findings or a tree from its JSON. This is the most flexible, and it is what `ADR-53` (Accepted) rules out: "No general escape hatch, ever. Not scripting, not a policy language, not compiled plugins", citing Vale, which removed external executables in 2017 and returned them sandboxed in 2021. It would also make `check`'s result depend on a program urzua cannot validate at load, and put an arbitrary process on the agent's editor path. Accepting it needs a new ADR that amends or supersedes `ADR-53`. A route that leaves `ADR-53` intact: the repository's own checker runs as its own adapter in garita's judge, beside urzua's, so garita merges both verdicts and urzua never runs the command.
  5. *Regex alone.* No new dependency and the budget is unchanged, but table, list and code-block rules stay approximate, and built-ins that need structure keep their own hand-written parsers.

  The maintainer decides which candidate, if any, joins regex for custom rules, and whether built-ins may use one that custom rules may not.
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
> | 2026-12-02 | Custom rules as structural rules over a parsed Markdown tree are added as an option beside regex, with the candidate parsers and their trade-offs, and the choice is left as an open question. **Why:** the maintainer, 2026-12-02, relayed verbatim by the org orchestrator from a voice transcript: "So the pros [sic] rules might use rajx [sic, regex]. But what about Pros [sic] where the parser like tree Setter [sic] still?" then "Treesitter", then "Or some parser, or a custom parser"; the orchestrator asked for the candidates, including a repository's own parser weighed against `ADR-53`, and their trade-offs to be written up with the choice left open. | **substantive** |
