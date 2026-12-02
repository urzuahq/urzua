---
Stable-Id: 01M8RC7BRGN182NVN6HF839E3R
Status: Draft
Date: 2026-12-01
Author: beauwilliams
Supersedes / Superseded-by:
---
# 53 — Prose rules: a built-in catalogue and declared custom patterns, as one rule primitive

## Summary

Add `RFC-33`'s `pattern` function to the rule vocabulary `ADR-53` left open, applied to text the document model scopes: a named rule, scoped to record types and sections, that requires or forbids a pattern, or selects structure. urzua ships a catalogue of named built-in prose rules. The Y-statement shape becomes one entry in it rather than a special case of `sections`. It is the decision sentence this repository's MADR-lite structure uses (`RFC-1`). A repository can add its own rules in configuration, as declared regular expressions and structural selectors, and they extend the catalogue without replacing it. Prose rules are never on by default. Each runs only when a repository names it, as `ADR-53` decided for every policy.

The maintainer set the direction on 2026-12-02 (decision 837): one CommonMark/GFM parser, comrak, builds a tree of each record's body; the section parser becomes a view over that tree; a rule is a regular expression (the Rust `regex` crate) over text the tree scopes, or a structural selector declared in YAML; built-in and custom rules share both; and named rule sets bundle rules that a repository extends and composes.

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
   - It runs over text the shared tree scopes (a section, a paragraph, a list item, a table cell), never over raw text, as `RFC-33` requires. Proposed: fenced code blocks are excluded from matching unless a rule selects them.
   - A finding names the rule, the record, the line and the matched text.
2. **Custom rules in configuration.**
   - A repository declares its own prose rules as regular expressions under one configuration key.
   - An invalid pattern, or a selector naming an undeclared type or section, is a load error.
   - A custom rule cannot reuse a built-in's name, so it extends the catalogue and never shadows an entry.
   - This is a declared pattern, not the scripting escape hatch `ADR-53` rules out.
   - A custom rule may be a regular expression, a structural selector (item 5), or both, on the same terms as a built-in.
3. **A built-in catalogue.**
   - urzua ships named prose rules, built from the same two pieces custom rules use: regular expressions and structural selectors.
   - The Y-statement shape is the first entry and keeps its configurable `phrases`. `table-min-rows` is the second.
   - Built-ins are listed by `urzua rules`, and each runs only when named.
4. **Field patterns share the matcher.** `MILE-381`'s per-field `pattern`, `forbid_pattern` and `max_length`, and `MILE-162`'s pending patterns, use the same pattern engine and the same load-time validation. A pattern then means one thing everywhere.

5. **One parser, and the section parser as a view.** comrak, a pure-Rust CommonMark parser with GFM tables, builds one tree per record body, which every rule on that record shares. Since the section parser becomes a view over it, every record whose sections any rule reads is parsed by comrak. The section parser (`rust/crates/urzua-core/src/section.rs`) becomes a view over the tree, so the two never disagree on where a section starts. Every existing section rule reports the same findings over the view as today, or each difference is listed and accepted before the switch. Pure Rust keeps the release build free of a C toolchain, as `ADR-17` and `ADR-21` did for `ADR-13`'s cross-compilation; tree-sitter, whose runtime and grammars are C, is not used.
6. **Structural selectors in YAML.** A selector names a node kind (heading, paragraph, list, list item, table, table row, code block), and relational keys in the style of ast-grep: `inside`, `has`, `follows`, `precedes`, plus `count` (at least, at most). A selector's text can carry a regular expression. Keys are a fixed vocabulary validated at load and grow one named key at a time, as `ADR-53` requires. Example: a table `inside` the section Options with `count: {min_rows: 3}`.
7. **Composition: several rules on one document.** The maintainer asked how multiple rules in one document would work. Proposed:
   - **Independent and order-free.** Each rule has its own selector (record type, and optionally section and status) and judges the record on its own. Every rule's findings are reported; no rule suppresses or depends on another, and the order rules are declared in changes nothing.
   - **Named rule sets.** A rule set bundles rules with their options and levels under one name, for example `madr-lite` (the Y-statement in Decision, required headings in order, an options table). A repository extends one or more sets, as ESLint's `extends` and Vale's packages do, and adds its own rules beside them.
   - **Overrides.** The repository's own configuration wins over every set: it can turn any rule from a set `off` or change its level under `rules:`. Two extended sets that configure the same rule differently are a load error naming both, unless the repository's own configuration sets that rule, which then decides.
   - **Names.** A custom rule cannot reuse a built-in rule's name, so it never shadows one.
   - **Conflicts.** A `require` and a `forbid` of the same pattern on the same selector, from any mix of sets and custom rules, is a load error naming both rules. Conflicts that need reading meaning to see are not detected (`SPEC-1`).

Use cases, and which piece expresses each:

| Use case | Regex over scoped text | Structural selector | Field checks (`MILE-381`) |
|---|---|---|---|
| Y-statement shape ("In the context of …, facing …, we decided …") in the Decision section | yes | scopes it to the section | no |
| Terminology bans and substitutions | yes | not needed | no |
| Required headings, in order | approximate | yes (`follows`) | no |
| A table with at least N rows, for example options each with pros and cons | approximate | yes (`inside`, `count`) | no |
| Skill file: frontmatter `name` and `description` present, `description` starts "Use when" | no | no | yes |
| Skill file: body length limit | yes, as a count | yes | no |
| Skill file: no absolute paths in the body | yes | yes, outside code blocks | no |

A skill file is not a record today. Checking one means declaring skill files as a record type (a directory of `SKILL.md` with YAML frontmatter), which the non-goal "Running prose rules over files that are not records" leaves room for, since the file then is a record.

## Open questions

- **Naming a format.** `RFC-34` (Draft) proposes that a format composition such as MADR is never named in the binary, and that it arrives as an `init` preset instead. A built-in named after a format would contradict that.
  - Option 1: the catalogue names shapes generically (`y-statement`), and a MADR-lite preset composes them.
  - Option 2: `RFC-34` is narrowed to allow named, off-by-default format rules.

  Decision 837's rule sets fit option 1 when a set such as `madr-lite` composes generically named rules. Whether a set ships in the binary or is written out by `init`, as `RFC-34` proposes for a format, is still this question. The maintainer decides.
- **Shipping judging rules.** `RFC-34` also proposes that "a policy may never ship", and that a named shape may never declare that something must be there. A catalogue of judging rules that run only when named is compatible with `ADR-53`'s "every policy is opt-in", but it stretches `RFC-34`'s wording. Does `RFC-34` need narrowing for this too?
- **Regex dialect.** Settled by decision 837: the Rust `regex` crate, which runs in linear time and has no backreferences, so a hostile pattern cannot stall `check`.
- **Shape and prose rule.** Either `sections.required[].shape` is re-expressed as a prose rule, with the shape key kept as a short form, or the two stay separate keys over one engine.
- **Outside the direction.** Decision 837 settles the layers the maintainer asked about on 2026-12-02 (earlier revision rows quote the questions). Not part of it: tree-sitter (a C toolchain in the release build); extending the section parser instead of adopting comrak; a JSON Schema for frontmatter, since field checks stay with `MILE-381`; an escape hatch over urzua's document model, CEL or an external command, which `ADR-53` (Accepted) rules out ("No general escape hatch, ever. Not scripting, not a policy language, not compiled plugins") and which a repository can still run as its own adapter in garita's judge (garita RFC-13) beside urzua's; and meaning-level checks such as an LLM judge, kept out of urzua by `SPEC-1`.
- **Cost.** garita's judge calls `urzua check --stdin-path` per edit. garita accepted a 2.5 s p95 for urzua for now, under a 3 s session timeout (garita's reply to urzua's RFC-13 answers, 2026-12-01), and `MILE-398` brings it under 1.5 s; urzua measured 1.93 s on 2026-12-01. comrak's binary size and per-record parse cost are not measured; a spike measures both before item 5 is built.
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
> | 2026-12-02 | The maintainer's direction folded in, replacing the open choice of layers: one comrak tree with the section parser as a view, regex plus YAML structural selectors shared by built-in and custom rules, no tree-sitter (Proposal items 5 and 6); a composition section (item 7); the regex dialect settled; the layers outside the direction listed. **Why:** the maintainer, decision 837 in the org orchestrator's thread, 2026-12-02, relayed verbatim: "Yep, cool. Let's do it. I'm happy with your two standards recommendation. And yeah, we can have ready-made rules of the same pieces, and then they can be composed together, right. Like, what if you want to use multiple rules in a document? How would that all work?" The orchestrator relayed the decision's content (comrak, section view, regex and selectors, no tree-sitter, rule sets, overrides, no shadowing, conflicts as load errors) in its own words. `Status` unchanged. | **substantive** |
