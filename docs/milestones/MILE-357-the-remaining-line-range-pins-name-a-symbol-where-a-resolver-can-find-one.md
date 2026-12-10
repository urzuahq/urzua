---
Stable-Id: 01M82K04HN351VS72Y5ZWWNKXA
Status: Planned
Phase: '1'
Track: embodiment-model
Implements: ADR-74
Blocked-on:
---
# 357 — The remaining line-range pins name a symbol where a resolver can find one

## What

The line-range pins left in `docs/` after `MILE-352` name the item they cite by symbol, or are recorded as ranges on purpose because no resolver can name it.

## Why

`MILE-352` retired the ranges that existed because a field and a method share a name, and found four more that exist for other reasons. Three pin a test function the `rust` resolver cannot end: `MILE-191` (`record_edit_hook_integration.rs#L457-L464`) and `MILE-198` (`harness_integration.rs#L363-L381`, `#L383-L417`) cite test functions whose bodies hold a `{` inside a string literal, so `brace_balanced` never closes and `path#name` reports "the end of the item is not found" (the blindness `SPEC-3` states for that end kind). One, `MILE-284` (`CONTRIBUTING.md#L31-L56`), cites a Markdown section, and this repository declares no resolver for `*.md`, although the `heading` end kind exists. Each goes stale whenever lines above it move. Fixing the first needs a decision: a new end kind that skips string literals (end kinds are append-only, `ADR-74` point 5) or a test written without the stray brace. The second is a `locator_resolvers` entry in `.urzua/config.yaml`, a protected path.

Two related limits were found in review of `#623`. `report.rs#Population::unreadable[field]` is ambiguous: the field entry is tried in the `impl Population` spans as well as the struct's, and it matches the parameter line `unreadable: usize,` of the multi-line signature of `fn detailed(` (lines 684 and 803 at the time), a limit of the field pattern, not of the kind suffix. And a typo the suffix makes likelier, `src/cfg.rs#Cfg::known [fn]` with a space before `[`, still parses as a path and is reported as a glob locator (add `glob` to its `locator_kinds`), which misleads; whether such a tail should be reported as a malformed kind is a design question, not decided here.

What building it found, per item. `MILE-191` and `MILE-198` now pin their three test functions by symbol: the strings holding a stray `{` moved into consts above each function, so `brace_balanced` closes it, and no range is kept for them. `Population::unreadable[field]` stays ambiguous and nothing in `docs/` needs it (`MILE-111` pins `[fn]`): its `field` entry is `name:` at the start of a line, tried in every `impl` span as well as the struct's (`container.spans: all`), so it matches the parameter line `unreadable: usize,` of `fn detailed(`; the signature line and the field line are the same text, and only a per-entry span scope (a resolver key that does not exist) or an indentation rule that would also drop fields nested at another depth could tell them apart, so the limit is kept, not built around. `MILE-284`'s range stays: a symbol is `seg := [A-Za-z_][A-Za-z0-9_.-]*` (`ADR-74`), and the heading `When your branch's re-pins conflict` holds spaces and an apostrophe, so no heading symbol can spell it, with or without a `markdown` resolver; naming it needs a grammar change, which is an `ADR-74` amendment. The whitespace-before-`[` decision is not made here.

## Done means

- `MILE-191` and `MILE-198` pin the test functions they cite by symbol, or this record says, for each range kept, why no symbol can name it.
- `Population::unreadable[field]` resolves to the field alone, or this record says why the field pattern keeps matching a signature's parameter line.
- A decision says how a symbol tail with whitespace before its `[` is reported.
- `MILE-284` pins the `CONTRIBUTING.md` section by a heading symbol through a declared Markdown resolver, or this record says why the range is kept.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-22 | Filed as planned work while delivering `MILE-352`: nothing built, no evidence yet. | **structural** |
> | 2026-11-22 | Recorded two limits found in review of `#623`: `Population::unreadable[field]` is ambiguous because the field pattern matches a multi-line signature's parameter line inside an impl span, and `Cfg::known [fn]` (a space before `[`) is reported as a glob locator; one item each. | **structural** |
> | 2026-12-10 | Partly delivered. Items 1, 2 and 4 are met by their own words: `MILE-191` and `MILE-198` pin their test functions by symbol, and this record states why `Population::unreadable[field]` stays ambiguous and why `MILE-284`'s range stays (the Why section, "What building it found"). What remains: item 3, how a symbol tail with whitespace before its `[` is reported (a malformed kind or a glob locator), a design decision that is not made here. | **structural** |
