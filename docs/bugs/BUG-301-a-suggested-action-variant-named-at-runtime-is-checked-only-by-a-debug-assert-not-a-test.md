---
Stable-Id: 01MACVZ03KBZEHVVW3T4PQF4XP
Status: Open
Found-in: 'the MILE-44 coverage tests of pull request 275 (2026-11-04), recorded as GitHub issue 280 and moved here on 2026-12-21'
Realized-by:
Implements:
---
# 301 — A suggested-action variant named at runtime is checked only by a debug assert, not a test

## What was wrong

Every `suggested_action` variant a rule emits must be declared in `RULE_TABLE`. The test that proves it,
`a_variant_a_rule_constructs_is_declared_in_the_table` in `rust/crates/urzua-core/src/rules/action.rs`,
reads rule sources for literal `ActionSource::new("...")` names only. A variant whose name is built at
runtime is invisible to it. At `origin/main` 6b128be that is 25 call sites in 18 files: the rule
modules `back_pointer` (four), `boundary`, `claim`, `decider`, `declaration` (two), `embodiment`, `index`
(two), `override_log`, `pin_attestation`, `pointer`, `relation` (two), `root_doc`, `schedule`, `sequence`
(two), `status` and `waiver`, plus `waive.rs` and `waiver.rs` in `urzua-core/src`. The list goes stale as
rules change; enumerate it with `grep -rn 'ActionSource::new(' rust/crates --include=*.rs | grep -v
'ActionSource::new("'`, leaving out `rules/action.rs` itself.

The reverse test, `a_declared_variant_is_constructed_by_some_rule`, has the same blind spot: it looks for
the quoted variant name, so a declared variant that only a runtime-named site constructs is reported as never
constructed unless its name also appears quoted somewhere in the rule sources.

An undeclared runtime-named variant is caught only by the `debug_assert!` in `resolve_action`, and only when
some test happens to reach that variant. In a release build the finding is reported with no
`suggested_action` and nothing says why, which is a silent no-op.

## Why nothing caught it

The coverage test was written as a source scan, which can see only string literals. Nothing
exercises every variant a runtime-named family can produce.

The fix is one of two shapes, as the issue proposed:

- make each family's variants compiler-enforced, with an enum per rule whose exhaustive match yields
  the declaration; or
- add a test that fails on any declared variant that no run of the acceptance corpora emits, and on any
  emitted variant the table does not declare.

## References

- `MILE-44` (Done) and `ADR-73`: every finding carries a suggested action. This is a gap in that
  milestone's proof, not in its delivered behaviour.
- Pull request 275, which added the literal-name coverage test.
- GitHub issue 280, where this was first written, closed by the maintainer's decision 4455 ("we don't
  use GitHub issues").

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-21 | Filed `Open`. **Why:** moved from GitHub issue 280 under decision 4455 (the maintainer, relayed by the org orchestrator on 2026-12-21): "we don't use GitHub issues ... move it into a record". The gap is still open at `origin/main` 6b128be. | **structural** |
> | 2026-12-21 | Corrected the call-site list from nine sites to the 25 in 18 files at `origin/main` 6b128be, with the grep that enumerates them, and noted the reverse test's blind spot. **Why:** the independent review of head edc9932 on pull request 902 found the first list incomplete; it also dropped the status and index families that issue 280 named. | **structural** |
