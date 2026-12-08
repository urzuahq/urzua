---
Stable-Id: 01M9A466SZ62AY5HEDC3PMYF0W
Status: Draft
Date: 2026-12-08
Author: beauwilliams
Supersedes / Superseded-by:
---
# 55 — An evidence locator can pin one list item of a structured file, chosen by a key's value

## Summary

Let an evidence locator pin one item of a list inside a structured file, chosen by the value of one of
the item's keys: `checks.yml#jobs::build::steps[name=cargo%20build%20--release]` pins the one step of
the `build` job whose `name:` is `cargo build --release`, and nothing else in the file. The engine
learns two generic things, both declared per resolver in `locator_resolvers`: a key path deeper than
one container level, and a list item selected by `[key=value]`. It learns nothing about YAML or
workflows. A selector that matches no item, or more than one, is a finding, never a fallback to the
job or the whole file.

## Motivation

`MILE-284` asks for fewer records pinned to a whole central file. Its revision row of 2026-11-19
narrowed the Rust files and left four groups whole-file, because no resolver can name a piece of them.
The maintainer's decision 1485 (org status page, 2026-12-08), answered verbatim: "c: Not met; write an
RFC for pinning one list item (a workflow step by its name)".

Measured on `main` at `580100da`:

- **33 records pin `.github/workflows/checks.yml` as a whole file, and none pins a part of it.** A
  pull request that changes any line of the workflow re-pins all of them. The last two that each added
  one step re-pinned 31 records apiece: #736 (one benchmark step in the `build` job) and #697 (an
  install step in the `test` job). #676, #528 and #482 re-pinned 31, 31 and 32.
  Each re-pin is a revision row and a reviewer's re-verification of a change that does not bear on
  the record, the review fatigue `ADR-74` was written against, and every pair of such pull requests
  conflicts in those records (`MILE-284`'s own why).
- **No resolver covers the file.** This repository declares a `yaml` resolver for `**/*.yaml`; the
  workflow is `.yml`. `urzua explain '.github/workflows/checks.yml#jobs::build'` reports "no locator
  resolver covers this file".
- **A job is the finest unit the resolver can name, and it is too coarse.** Run against a copy of the
  workflow named `.yaml`, `#jobs::build` resolves; `#jobs::build::steps` is refused, "only one
  container level is supported; a member of a member is not (resolver 'yaml')" (`ADR-74` point 5), and
  `#jobs::build::steps[name=x]` is a malformed kind suffix. The `build` job holds eleven steps and the
  `test` job eight, so both #736 and #697 would still have staled every record pinned to the job they
  touched.
- **Steps have no stable token name.** A step's `name:` is prose (`cargo deny (advisories, bans,
  licenses, sources)`, `cargo nextest, shard ${{ matrix.shard }} (and no leaked fixture
  directories)`); 2 of the file's steps carry an `id:`. One name, `install the pinned toolchain
  (rustup auto-detects rust-toolchain.toml)`, appears in five jobs, unique within each.

The other two groups `MILE-284` lists, `Makefile` (20 records) and `scripts/generate-rule-table.py`
(12), have no resolver either, but a Makefile target and a Python function are single-level symbols a
resolver can already express in config; they need no engine change and are not this RFC's.

## Proposal

### 1. Grammar

`ADR-74`'s `symbol` gains a deeper path and a closing item selector:

```
symbol   := seg ( "::" ( seg | "<" seg ">" ) )* [ "[" kind "]" | item ]
item     := "[" key "=" value "]"
key      := [A-Za-z_] [A-Za-z0-9_-]*
value    := ( unreserved | "%" HEX HEX )+        unreserved := [A-Za-z0-9_.~-]
```

The `=` tells an item selector from a kind suffix (`[fn]`), and the two never combine. The selector
closes the symbol: it sits after the last segment and before any anchor, so
`checks.yml#jobs::build::steps[name=cargo%20fmt%20--check]@sha256:<hex>`. `value` is the
percent-encoded UTF-8 of the key's value, because a locator holds no whitespace, `,`, `#` or `@`
(`ADR-74` point 1) and real step names hold all of them. A malformed selector (`[name=]`, `[=x]`, a bad
`%` escape, two selectors) is reported by `embodiment.locator-exists` as malformed, naming the
grammar, never read as a path. No locator in this corpus has a `[` followed by `=` after its last `#`,
so nothing that parses today changes meaning. The authoring route stays `urzua explain` (`ADR-74`
point 7), which prints the encoded form ready to paste.

### 2. Resolution, through the declared resolver only

**Depth.** A resolver may declare that a member can contain members (a key such as `nested: true`;
the name is `SPEC-3`'s). Then `jobs::build::steps` resolves level by level: the container span of
`jobs`, the member `build` at direct-child depth inside it, the member `steps` at direct-child depth
inside that, each with the member entries the resolver already declares and each counted by `ADR-74`'s
rule (none is "not found" naming the segment, more than one is ambiguous with each line). A resolver
that does not declare it keeps today's one-level limit and its message. This changes `ADR-74` point 5
and needs its amendment.

**Items.** A resolver may declare an `item` entry: a `start` pattern for an item's first line, an
`end` from `ADR-74`'s closed set, and a `key` pattern with `{key}` and `{value}` placeholders, both
substituted after regular-expression escaping (the value after decoding). For this repository's YAML
the entry would read, as config the repository owns:

```yaml
item:
  start: '^\s*-\s'
  end: indent
  key: '^\s*(-\s+)?{key}:\s*{value}\s*$'
```

`steps[name=v]` resolves inside the span of `steps`: the lines matching `item.start` at direct-child
depth are the items; within each item, the lines at the item's own direct-child depth (its first line
included) are tested against `key`. The span hashed is the one item, ended by its end kind, with
`leading` applied, under `ADR-74` point 3's bytes. Nothing in the engine names YAML, `-`, `name` or a
workflow: an Ansible task list by `name`, a Kubernetes container list by `name` or an OpenAPI parameter
list by `name` resolve with the same entry, and a JSON or TOML array of tables would declare its own.

### 3. When it does not resolve: a finding, never a wider pin

`embodiment.locator-exists` reports each case with the locator and its reason, and the locator is not
also judged for drift (`ADR-74` point 6):

- the list span has no items at all ("`jobs::build::steps` holds no list items the resolver `yaml`
  recognises"), distinct from
- items exist and none has the key ("3 items examined, none has key `name`"), distinct from
- items have the key and none has the value ("11 items examined, no `name` equals `cargo fmt`"), and
- more than one item has the value: ambiguous, each candidate's line named. Never first match.
- the resolver declares no `item` entry: the selector is unsupported for that file type.

Each message counts what it examined, so a selector that matched nothing reads differently from one
that examined nothing (`SPEC-1`, no silent no-op). No case falls back to the job, the list or the
file. `urzua fix --rebaseline` refuses a selector that does not resolve, per pin, as it refuses any
unresolved scope.

### 4. Renaming, reordering and editing a step

- **Rename.** The old value no longer matches: reported "no `name` equals ..." on the next check. It is
  repaired by editing the selector in the record, a visible diff a reviewer reads, never by a re-pin
  that hashes whatever is there now. The engine does not guess which new item was the old one.
- **Reorder, insert or delete another step.** The pinned item's lines are unchanged, so its pin stays
  fresh. This is the case #736 and #697 hit.
- **Edit the step itself** (its `run:`, an `if:`, its own lines). Drift, as it should be.
- **Duplicate a name** inside one list. Every record pinning that name is reported ambiguous until one
  is renamed; a value repeated in other jobs is not ambiguous, since only one list is searched.

### 5. Configuration this needs, which is the maintainer's

- A resolver that covers `*.yml`. The resolver glob has no `{yaml,yml}` alternation, so it is a second
  entry or a changed glob; two resolvers that cover one file stay a load error (`ADR-74` point 5).
  This alone, with no engine change, makes `checks.yml#jobs::build` pinnable today.
- The `nested` and `item` declarations on that resolver once built.

Both are edits to `.urzua/config.yaml`, a protected path, so they are the maintainer's.

## Alternatives considered

| Option | For | Against |
|---|---|---|
| A. Job level only: add a `*.yml` resolver and pin `jobs::<job>` | Config only, no engine change, available at once | Adding a step to a job stales every record pinned to that job; #736 and #697 each added a step to a job the records would pin |
| B. Line ranges (`#L127-L128`) | Work today on any file with no resolver (`ADR-74` point 4) | Inserting a step above shifts every range below it, which is the change these pull requests make; trades whole-file staleness for positional staleness |
| C. Split the workflow into one file per concern | No engine work; each file has fewer pinning records | A workflow file is GitHub's unit of triggers and `needs:`, so the `result` job that gathers the others cannot span files; it moves the fan-out to whichever file a step lands in rather than ending it; a protected path |
| D. Select by position (`steps[3]`) | Simple grammar, no encoding | Stales on any insertion above, as B does |
| E. Select by `id:` only | `id` is a token, so no encoding; native workflow schema | 2 steps carry one; every other step would need an `id` added for the record's sake, the objection `ADR-74` option C raised against markers. The proposal covers `[id=base]` with the same mechanism |
| F. Back-pointers from the workflow to the records (`MILE-284`'s other route) | No locator change | Puts record ids into the workflow; the record no longer pins the code its claim rests on |

## Open questions

- **Value encoding.** Percent-encoding is exact and fits the existing grammar, and it is hard to read
  (`cargo%20deny%20%28advisories%2C%20bans%2C%20licenses%2C%20sources%29`). A quoted form
  (`[name="cargo fmt --check"]`) reads better but needs `Realized-by`'s comma split and `ADR-74`'s parse
  order to learn quoting. Which?
- **Raw text or the scalar's value.** Matching the line's text after the key means `name: 'x'` and
  `name: x` differ, and a folded or multi-line name cannot be matched. Is raw text enough, with the
  resolver's pattern allowing optional quotes, or does the value need unquoting rules, and whose?
- **Depth.** Unlimited nesting once declared, or a declared maximum? And may a member follow a
  selector (`steps[name=x]::run`), or does the selector always end the symbol, as proposed?
- **`leading` for YAML.** A comment above a step (the four lines above the MILE-398 benchmark step)
  explains it. Should the YAML resolver declare `leading: '^\s*#'` so the comment is pinned with the
  step, accepting that a comment edit is drift?
- **Record route.** One amendment to `ADR-74` covering both depth and items, or a new ADR that
  narrows it?
- **Migration.** After the build, are the 33 records moved to step pins by one `fix --pin --replace`
  pass, and what is the before and after count `MILE-284`'s second item records?

## Non-goals

- A YAML parser, or any knowledge of GitHub Actions, in the engine.
- Resolvers for `Makefile` targets or Python functions: single-level symbols, config only, filed
  separately if wanted.
- Any change to file-level pins, line ranges or the kind suffix, or to the bytes an existing scoped
  pin hashes.
- Guessing a renamed item.

## References

- `MILE-284`: whole-file pins on central files; this RFC is its route for `checks.yml`.
- `ADR-74`: the locator grammar, resolvers, end kinds and the findings for an unresolved scope, with
  its amendments of 2026-11-05 (member lists) and 2026-11-22 (kind suffix, `MILE-352`).
- `ADR-64`: structured in, structured out. `ADR-67`: file-level pins. `SPEC-1`: config-driven, no
  silent no-op. `SPEC-3`: `locator_resolvers` key names. `SPEC-8`: re-baselining refuses an
  unresolved scope.
- `MILE-185`: scoped pins, the build of `ADR-74`. `MILE-84`: commit anchors, which share the grammar.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Initial record, `Status: Draft`. **Why:** the maintainer's decision 1485 (org status page, 2026-12-08): "c: Not met; write an RFC for pinning one list item (a workflow step by its name)". | **structural** |
> | 2026-12-08 | #676's re-pin count corrected from 30 to 31 (records whose `checks.yml` pin changed in that commit). `Status` unchanged. **Why:** an independent review of #746 found the count wrong. | **structural** |
