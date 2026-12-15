---
Stable-Id: 01M8RC7E64H4XDHSZFJH5VH2VH
Status: Planned
Phase: '1'
Track: section-checks
Blocked-on: RFC-53 -- whether a built-in may name a format is decided there
Priority: P3
---
# 385 — urzua ships a catalogue of named built-in prose rules, the Y-statement among them, each off until a repository names it

## What

urzua ships a catalogue of named built-in prose rules that a repository turns on by name and configures, and that its own declared rules (`MILE-384`) extend. The Y-statement shape (the decision sentence of this repository's MADR-lite structure, `RFC-1`) and `table-min-rows` become catalogue entries instead of special cases of `sections`. Built-ins use the same two pieces as custom rules, regular expressions and structural selectors. Named rule sets, such as `madr-lite`, bundle rules with options and levels; a repository extends one or more and can turn off or re-level any rule from a set (`RFC-53` item 7).

## Why

The engine already ships prose checks, each wired through its own key: the `y-statement` and `table-min-rows` shapes under `sections.required`, the closing verbs of `claim.status-agreement`, and the placeholder words of `field.quality` (`MILE-233` moved their vocabularies into configuration one at a time). A repository cannot list them in one place, and a new one means another key. A catalogue gives one place to list, turn on and configure them, with the same matcher custom rules (`MILE-384`) and field patterns (`MILE-381`) use (`RFC-53`).

## Done means

- `urzua rules` lists each built-in prose rule with its options. A built-in runs only when a repository names it, and a configuration that names none behaves as before.
- The Y-statement check is a catalogue entry with its configurable `phrases`, and a configuration using today's `shape: y-statement` key reports exactly the same findings, shown by the existing section-shape tests passing unchanged.
- `table-min-rows` is a catalogue entry on the same terms.
- A repository's own prose rule and a built-in run side by side, and a test shows both reporting on one record.
- A repository that extends a rule set gets its rules at the set's levels; turning one `off` or changing its level under `rules:` takes effect, and a test shows both.
- Two extended sets configuring one rule differently are handled as `RFC-53` settles; its proposal is a load error naming both, unless the repository's own configuration sets that rule.
- A custom rule named like a built-in is a load error.
- `SPEC-2`, `SPEC-3` and the configuration reference document the catalogue, and the decision `RFC-53` leaves open on naming a format is applied as decided.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record. **Why:** the maintainer's direction of 2026-12-01, given in the org orchestrator's thread and relayed in its words: "urzua ships a built-in set of prose/format rules (regex or parser based). MADR-lite becomes one built-in rule among them, not a special case." and "A repo can add its own custom rules in config (user-configured regexes), extending the built-ins rather than replacing them." The relay is not the maintainer's own wording. | **structural** |
> | 2026-12-01 | Review fixes: AGENTS.md quoted in full (a PR or review citation also satisfies it), the proposal placed as `RFC-33`'s `pattern` function in the vocabulary `ADR-53` left open, the Y-statement's origin corrected, and the revision row's source stated. | **structural** |
> | 2026-12-01 | The direction's source, in the maintainer's own words, replacing the paraphrase of the first row: the maintainer, relayed verbatim by the org orchestrator on 2026-12-01 from a voice transcript: "we also want Erzua [sic] to support, you know, skill files and also to support pros [sic], right? So pros [sic] rules with regexes and then custom regexes. So MADR Lite is one single regex rule, but we can have other custom rules and you can have user configured custom regexes, right? ... So they can extend. We have a built-in set of regexes or parses [sic], but then they can extend it out with their own." | **structural** |
> | 2026-12-02 | What and Done means updated to the decided direction: built-ins share regex and structural selectors with custom rules, and named rule sets are extended and overridden; conflicts between two sets follow `RFC-53`'s proposal, which decision 837 did not decide. **Why:** the maintainer's direction, decision 837 in the org orchestrator's thread, 2026-12-02, relayed verbatim: "Yep, cool. Let's do it. I'm happy with your two standards recommendation. And yeah, we can have ready-made rules of the same pieces, and then they can be composed together, right. Like, what if you want to use multiple rules in a document? How would that all work?" The orchestrator relayed the decision's content in its own words; `RFC-53` records it. | **substantive** |
