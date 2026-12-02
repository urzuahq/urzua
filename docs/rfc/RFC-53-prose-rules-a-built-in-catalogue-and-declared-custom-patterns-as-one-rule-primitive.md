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
   - **Option: further declarative layers beside regex.** A custom rule may instead select structure in a parsed Markdown tree, check the frontmatter against a schema, or (only if `ADR-53` is revisited) run an expression or an external command over urzua's document model. The open question "Which layers custom rules may use" sets out the layers and their trade-offs; this RFC does not choose.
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
- **Which layers custom rules may use.** The maintainer asked, 2026-12-02: "So the pros [sic] rules might use rajx [sic, regex]. But what about Pros [sic] where the parser like tree Setter [sic] still?" then "Treesitter", then "Or some parser, or a custom parser", and then what the industry options are for rules such as "in the context of X" and for skill-file formats. The options as layers, each declared in configuration, each validated at load, each scoped by record type, section and status:

  1. *Regex over scoped section text (the Vale model).* Vale's check kinds map onto it: existence (a phrase must not appear), substitution (use Y for X), occurrence (at most or at least N), sequence (A before B), capitalization, metric (a computed count against a limit). Pros: no new dependency; the Rust `regex` crate runs in linear time, so a hostile pattern cannot stall `check`; the shape this RFC already proposes. Cons: blind to structure, so a table, a list or the order of headings is approximated by text.
  2. *Structural selectors over a standard CommonMark tree.* comrak or pulldown-cmark, both pure Rust, parse the body (both parse GFM tables once that extension is turned on). A rule selects nodes with relational keys in the style of ast-grep (`inside`, `has`, `follows`, `precedes`) plus a `count` urzua adds, declared in YAML, for example "a table inside section Options with at least 3 rows". Pros: no C toolchain, unlike tree-sitter, whose runtime and grammars are C and would bring a C toolchain into a release build kept pure Rust by `ADR-17` and `ADR-21` for `ADR-13`'s cross-compilation; a fixed key vocabulary grows one named key at a time, as `ADR-53` requires. Cons: a second parser can disagree with the section parser on where a section starts (a setext heading, a `##` line inside an HTML block), so either a rule's matches are mapped back to the section parser's sections with disagreements reported, or the new parser replaces it; the key vocabulary is urzua's to design and maintain; binary size and per-record cost are not measured. The same keys could sit over two other parsers: tree-sitter (an existing query language, at the cost of the C toolchain above), or urzua's own section parser extended to tables, lists and code blocks (no dependency and no second parser to disagree with, but urzua then maintains a partial Markdown parser whose unmodelled constructs a rule cannot see).
  3. *Frontmatter checked against a JSON Schema.* urzua already checks required and known fields, statuses and pointers, and `MILE-381` plans per-field `pattern`, `forbid_pattern` and `max_length`. A declared JSON Schema per type would add types, enums, lengths and nested objects in a standard vocabulary editors already understand. Pros: standard, widely tooled, declarative. Cons: a second way to declare fields beside `required_fields`/`known_fields`, so the two must be reconciled or one derived from the other; a pure-Rust validator is a new dependency.
  4. *An escape hatch over urzua's JSON document model.* Either CEL, an expression language that is deterministic and not Turing-complete, evaluated over the record's fields and sections as urzua exports them, or a declared external command that reads that JSON and returns findings. Both cross `ADR-53` (Accepted): "No general escape hatch, ever. Not scripting, not a policy language, not compiled plugins", which cites Vale removing external executables in 2017 and returning them sandboxed to near-uselessness in 2021. CEL is bounded and can be type-checked at load, but it is a policy language; an external command makes `check`'s result depend on a program urzua cannot validate, and puts an arbitrary process on the agent's editor path. Either needs a new ADR that amends or supersedes `ADR-53`. A route that leaves `ADR-53` intact: the repository's own checker runs as its own adapter in garita's judge (garita RFC-13), beside urzua's, and garita merges the verdicts.
  5. *Meaning-level checks (an LLM judge).* Out of urzua: `SPEC-1` holds permanently that structural presence is not content-scope correctness, and `check` never claims to verify a section's meaning. At most advisory, through garita, never blocking from urzua.

  Facts every layer meets:
  - urzua parses Markdown with its own section parser (`rust/crates/urzua-core/src/section.rs`) and no Markdown library. It counts only ATX headings, not indented four or more spaces, and skips fenced code blocks and HTML comments.
  - garita's judge calls `urzua check --stdin-path` per edit. garita accepted a 2.5 s p95 for urzua for now, under a 3 s session timeout (garita's reply to urzua's RFC-13 answers, 2026-12-01), and `MILE-398` brings it under 1.5 s; urzua measured 1.93 s on 2026-12-01. A parse built only for records whose type names a rule that needs it, and shared by every such rule on that record, adds nothing to repositories that declare none.

  Use cases, and the lowest layer that expresses each:

  | Use case | Layer 1 regex | Layer 2 structure | Layer 3 schema |
  |---|---|---|---|
  | Y-statement shape ("In the context of …, facing …, we decided …") in the Decision section | yes, as a sequence | not needed | no |
  | Terminology bans and substitutions | yes | not needed | no |
  | Required headings, in order | approximate | yes (`follows`) | no |
  | A table with at least N rows, for example options each with pros and cons | approximate | yes (`inside`, `count`) | no |
  | Skill file: frontmatter `name` and `description` present, `description` starts "Use when" | partly | not needed | yes |
  | Skill file: body length limit | yes, as a metric | yes | no |
  | Skill file: no absolute paths in the body | yes | yes, outside code blocks | no |

  A skill file is not a record today. Checking one means declaring skill files as a record type (a directory of `SKILL.md` with YAML frontmatter), which this RFC's non-goal "Running prose rules over files that are not records" leaves room for, since the file then is a record.

  The maintainer decides which layers custom rules may use, whether built-ins may use a layer custom rules may not, and whether any layer 4 route is worth a new ADR.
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
> | 2026-12-02 | The option restructured as declarative layers (regex in the Vale model, structural selectors over a CommonMark tree, frontmatter against a JSON Schema, an escape hatch weighed against `ADR-53`, meaning-level checks kept out per `SPEC-1`), with use cases including skill files; the choice stays open. **Why:** the maintainer asked what the industry options are for rules such as "in the context of X" and for skill-file formats; the org orchestrator relayed the question and the layered frame on 2026-12-02. The relay is not the maintainer's own wording. | **substantive** |
