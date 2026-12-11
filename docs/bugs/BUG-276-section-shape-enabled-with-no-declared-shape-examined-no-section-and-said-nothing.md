---
Stable-Id: 01M9HG94BZHNMNWN2M0KFYNDD9
Status: Fixed
Found-in: review of PR 816, reading the config that greenfield `urzua init --types milestone` wrote
Realized-by: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#no_profile_enables_a_rule_that_examines_no_record_it_declares@sha256:7f79330c4a3b4eaf04293d5217cc0531a4c34aabc4fcfba6a6c1a6b8a6d60cbe
Implements: MILE-341
---
# 276 — section.shape enabled with no declared shape examined no section and said nothing

## What was wrong

With `section.shape` enabled and every `sections.required` entry declaring no `shape`, the rule ran over zero sections and `check` said nothing, so a clean report was indistinguishable from a rule that had nothing to judge. Greenfield `urzua init --types milestone` wrote exactly that configuration: it enabled `section.shape` while its `sections.required` entries declared no `shape`.

## Why nothing caught it

No test asked whether a rule a profile enables has any record type that declares the key it reads. The rule looked at the wrong declaration, so the enabling and the scope never met. `MILE-341` makes each rule report the types it judges from its own declaration, and `check` now reports `config.scope-matches-nothing` for this configuration.

## References

`MILE-341`; the test `no_profile_enables_a_rule_that_examines_no_record_it_declares` runs `init` for every profile and fails on any `config.scope-matches-nothing` finding.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-11 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#no_profile_enables_a_rule_that_examines_no_record_it_declares@sha256:7f79330c4a3b Reason: the test runs init for every profile and fails on a config.scope-matches-nothing finding **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-11 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
