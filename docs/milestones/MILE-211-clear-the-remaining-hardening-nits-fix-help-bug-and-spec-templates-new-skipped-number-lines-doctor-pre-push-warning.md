---
Stable-Id: 01M6SSWJYRSZGQ0QWJYPMXXTF9
Status: InProgress
Phase: '1'
Track: user-docs
Blocked-on: null
Priority: P1
Target: 2026-12-18
---
# 211 — Clear the remaining hardening nits: fix help, bug and spec templates, new skipped-number lines, doctor pre-push warning

## What

Clear four small leftovers of Phase 0 hardening: the stale `fix` help text, the `bug` and `spec` templates that show the wrong statuses and a stray toml block, the one stderr line per skipped number in `urzua new`, and the `doctor` warning for a missing pre-push hook where only a pre-commit hook is wired.

## Why

They are nits from the adopter end-to-end second pass (N8, M5 rest) and the first-pass cli and config reviews (`fix --help`, `templates/bug.md`, `templates/spec.md`), still open on main at `4c5de6f1` with no record. `new` prints 91 lines on a clone that holds 91 waivers and is killed by SIGPIPE when piped through `head`.

## Done means

- `fix --help` describes what `fix` applies today. — evidence: test:rust/crates/urzua-cli/tests/fix_paths_integration.rs#fix_help_names_every_repair_and_mode_it_applies@sha256:e929a222324e7e4958a73576b7c992e6e78914016ffbf69a26b331ad4c17509a
- `templates/bug.md` lists the statuses the `bug` type declares.
- `templates/spec.md` has no toml block.
- The harness lock is refreshed. — waived: process-outcome -- the lock already matches the bundle (`urzua harness status` reports every file ok), so refreshing it changes no file and no file evidences the item; PR #828 records the outcome; the maintainer's decision of 2026-12-10: "Yeah, we can waive it as a process outcome"
- `urzua new` prints one line naming the skipped range, not one per number; a test fails before the change. — waived: superseded-by-decision (ADR-93) -- ADR-93's Amendment of 2026-11-07 (#401) removed the per-number stderr lines and reports every skipped number in the `skipped` list of `urzua new`'s JSON (`NewReport.skipped`, one `{number, reason}` entry for each skipped number and reason), so `new` prints nothing for a skipped range; the maintainer's decision of 2026-12-10: "Yeah, we should add a pre-push-off setting and then I think we should waive the item as superseded by that amendment."
- `doctor` warns only for a hook the repository's configuration says it wires, and a repository wiring only pre-commit gets no pre-push warning. — evidence: test:rust/crates/urzua-cli/tests/hooks_off_integration.rs#doctor_warns_for_a_missing_pre_push_unless_the_hook_is_declared_off@sha256:65e0d594ecf92787d5c2b50607e2916fbefee672d924b94db497b0f548d345da, test:rust/crates/urzua-cli/tests/hooks_off_integration.rs#doctor_still_warns_for_a_pre_commit_that_is_not_wired_when_pre_push_is_off@sha256:76a80752ac33677feebd9e6c009465c2b1a11d33744217e1f113a76a6ae619f0
- A patch changeset names the CLI changes. — waived: process-outcome -- a changeset fragment is consumed by the release, and no durable file evidences it before CHANGELOG.md is written; the PR that delivered this milestone added it and the release notes carry it

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-07 | Initial record. **Why:** deferred during Phase 0 hardening and tracked by no record. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-12-10 | Partly delivered, still `Planned`: `fix --help` now describes what `fix` applies (test `fix_help_names_every_repair_and_mode_it_applies`). The bug and spec template edits and the harness lock need a protected path or no change: the template edits ship as a patch for a person to apply, and the lock already matches the bundle (`urzua harness status` reports every file ok). `urzua new` already prints nothing for a skipped number (ADR-93, Amendment of 2026-11-07; test `new_skips_a_number_claimed_on_another_branch_and_reports_it_in_json`), so the item's one-line outcome needs a maintainer decision. `doctor` cannot know which hook a repository wires: `hooks` has no way to say a hook is not wired, and `SPEC-3` says an absent key takes its default; that item needs a decision. **Why:** `MILE-211` is open to the items that remain. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/fix_paths_integration.rs#fix_help_names_every_repair_and_mode_it_applies@sha256:32b8ee3edb3c Reason: test locator for the delivered Done means item: the fix --help text test **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: test:rust/crates/urzua-cli/tests/hooks_off_integration.rs#doctor_warns_for_a_missing_pre_push_unless_the_hook_is_declared_off@sha256:65e0d594ecf9, test:rust/crates/urzua-cli/tests/hooks_off_integration.rs#doctor_still_warns_for_a_pre_commit_that_is_not_wired_when_pre_push_is_off@sha256:76a80752ac33 Reason: test locators for the doctor pre-push-off Done means item **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 7 items resolved, 2 waived) computes to Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-10 | Two items closed on the maintainer's decision of 2026-12-10: "Yeah, we should add a pre-push-off setting and then I think we should waive the item as superseded by that amendment." `hooks.<hook>` may be `off` (SPEC-3 0.192; tests in `hooks_off_integration.rs`), so a repository wiring only pre-commit declares `pre-push: off` and `doctor` stays quiet about it; the `urzua new` item is waived as superseded by the ADR-93 amendment of 2026-11-07 (#401), whose `skipped` list in the JSON carries every skipped number and its reason. Items with no evidence yet: the `bug` and `spec` template edits, which are a protected path and ship as a patch for a person to apply, and the harness lock, which already matches the bundle and has no file that evidences it. **Why:** `MILE-211` is `InProgress` until those are delivered or waived. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/fix_paths_integration.rs#fix_help_names_every_repair_and_mode_it_applies` (lines 251-269) 32b8ee3edb3c -> e929a222324e. Reason: fix_help_names_every_repair_and_mode_it_applies now asserts on the Fix description before Usage (the status repair, the missing inverse, each mode and closing trailers) instead of the option table; the command it runs is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | The harness-lock item waived as `process-outcome` on the maintainer's decision of 2026-12-10: "Yeah, we can waive it as a process outcome". The lock already matches the bundle (`urzua harness status` reports every file ok), so no file evidences the item; the item text is unchanged. `fix --apply` computes no repair: `Status` stays `InProgress` because the `bug` and `spec` template items have no evidence yet. **Why:** the item can never gain a locator, and a waiver records that instead of leaving it unresolved. | **structural** |
> | 2026-12-10 | Review of PR #828: the changeset item keeps the corpus's standard `process-outcome` waiver (as on MILE-129 and MILE-370): `.changeset/fix-help-current.md` names the `fix --help` and `--reason` refusal changes, but the release consumes it, so it cannot be cited as evidence. The decision quotes above now name the maintainer's decision of 2026-12-10 instead of the conversation it was relayed in, and the quotes are unchanged. The `bug` and `spec` template items still have no evidence, so `Status` stays `InProgress`. **Why:** a cited changeset file is missing after the release, which `embodiment.locator-exists` blocks. | **structural** |
