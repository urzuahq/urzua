---
Stable-Id: 01M9EBHWCKSAFFHEPJ41DDEN3T
Status: InProgress
Phase: '1'
Track: harness
Implements: ADR-114
Blocked-on: —
Priority: P1
Target: 2026-12-18
---
# 417 — Build ADR-114: hooks that cannot run urzua report, and the edit-time refusal narrows

## What

The hooks and guardrails behave as `ADR-114` decides. A git hook or the editor hook that cannot get a
verdict from urzua prints the `not-run` report and lets the action happen. `protected-paths` allows an
unjudged edit with a report. The edit-time refusal covers only the paths that disable noticing, and
every other protected path is reported after the edit. The documentation says which acts are refused
and which are only reported.

## Why

The maintainer accepted `ADR-114` on 2026-12-09 (status page task 2348), deciding accepted `RFC-56`.
Its Consequences name this work: the `.git-hooks` scripts and `.urzua/config.yaml` change (protected
paths, so Apply cards), and `docs/reference/agent-harness.md`, `docs/reference/ci.md`, `SPEC-19` and
`AGENTS.md`'s accepted-risk list are rewritten to say what is refused and what is only reported.
Declaring `cannot_run: report` in `describe` is `MILE-370`'s, since it waits on the contract's RFC-9.

## Done means

- With urzua not on `PATH`, `pre-commit`, `pre-push` and the hooks `urzua hooks install` writes print the contract's `not-run` report and exit 0, and the editor hook's fallback lets the edit through with that report; integration tests in `rust/crates/urzua-cli/tests/` show each. — evidence: test:rust/crates/urzua-cli/tests/hooks_not_run_report_integration.rs#the_installed_hook_reports_not_run_and_commits_without_urzua_or_when_it_dies@sha256:d900325d94a2dd63c38672ec4fae65a680e1af734a17195d2d92c448115ea778, test:rust/crates/urzua-cli/tests/hooks_not_run_report_integration.rs#the_framework_entry_reports_not_run_without_urzua_or_when_it_dies@sha256:bb8891fc14888c1629d17f59410b056f3c2260dd75f322e97740bbc42f95a282, test:rust/crates/urzua-cli/tests/harness_hook_failure_integration.rs#without_a_working_binary_every_configuration_lets_the_edit_through_with_the_not_run_report@sha256:dd0002c51dd28794c684c0ee4ad6a38ce7102c7bf9d92874ce9cd168ec735753
- A configuration can name the protected paths refused at edit time separately from those only reported after the edit, and an edit to a reported-only path through `urzua harness run edit` is allowed and appears in the post-command report; an integration test shows both kinds of path. — evidence: test:rust/crates/urzua-cli/tests/harness_hardening_integration.rs#a_protected_path_outside_refuse_at_edit_is_allowed_and_reported_after_the_edit@sha256:175770291e008e8a9f4b138f03fd7109b6942389bfa318ab7edb2d745d3dcbc2
- This repository's `.urzua/config.yaml` sets `protected-paths` to `on_unjudged: allow` and refuses at edit time only `.github`, `.urzua/config.yaml`, the override log and the harness lock and cache, and its `.git-hooks` scripts report instead of blocking; both are maintainer Apply cards.
- `docs/reference/agent-harness.md`, `docs/reference/ci.md` and `SPEC-19` state which acts are refused and which are reported, each spec with a revision row, and `AGENTS.md`'s accepted-risk list matches (a maintainer Apply card). — evidence: spec:docs/reference/agent-harness.md, spec:docs/reference/ci.md, spec:docs/specs/SPEC-19-repository-agent-guardrails.md, code:AGENTS.md@sha256:5e07c425e5d7709541552ee32182012edaf9d86bb184b7e6e1ec49f6918f15c8

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Planned`. **Why:** `ADR-114`, accepted by the maintainer on 2026-12-09 (status page task 2348), names this work in its Consequences. | **structural** |
> | 2026-12-09 | Partly delivered by branch `mile-417-adr-114-hooks`; `Status` stays `Planned` and no `Realized-by` is set, since items 1, 3 and 4 are not all delivered. Delivered: the engine half of item 1 (the hook text `urzua hooks install` writes, `hooks run` and the editor hook's fallback print the `not-run` report and let the action through; `hooks_not_run_report_integration.rs`, `harness_fallback_integration.rs`, `harness_hook_failure_integration.rs`), item 2 (`protected-paths.refuse_at_edit`; `harness_hardening_integration.rs#a_protected_path_outside_refuse_at_edit_is_allowed_and_reported_after_the_edit`), and the documentation half of item 4 (`agent-harness.md`, `ci.md`, `SPEC-19` 0.41, `SPEC-3` 0.190, `SPEC-15`). Remaining, all maintainer Apply cards on protected paths: `.git-hooks/pre-commit` and `pre-push` reporting instead of blocking (item 1), this repository's `.urzua/config.yaml` (item 3), and `AGENTS.md`'s accepted-risk list (item 4). | **structural** |
> | 2026-12-10 | Items 1, 2 and 4 carry evidence, each test run and passing on `main`; `Status` stays as the engine computes it and no `Realized-by` is set. The `.git-hooks/pre-commit` and `pre-push` of this repository now report instead of blocking, and `AGENTS.md` states which acts are refused and which reported; no test runs those two scripts, so item 1's tests are the ones for the hooks `urzua hooks install` writes. Remaining: item 3 as written. This repository's `protected-paths` is `on_unjudged: allow`, but its `refuse_at_edit` is `.github/workflows` and `.github/actions`, not `.github`, `.urzua/config.yaml` and the rest the item names, and the item's text is not rewritten to match. Meeting it needs either that configuration change (a maintainer Apply card) or a waiver quoting the maintainer's scope change. **Why:** `#797` narrowed the list after this item was written. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 4 locators pinned, 1 file-level, 3 scoped. Evidence: rust/crates/urzua-cli/tests/hooks_not_run_report_integration.rs#the_installed_hook_reports_not_run_and_commits_without_urzua_or_when_it_dies@sha256:d900325d94a2, rust/crates/urzua-cli/tests/hooks_not_run_report_integration.rs#the_framework_entry_reports_not_run_without_urzua_or_when_it_dies@sha256:bb8891fc1488, rust/crates/urzua-cli/tests/harness_hardening_integration.rs#a_protected_path_outside_refuse_at_edit_is_allowed_and_reported_after_the_edit@sha256:175770291e00, AGENTS.md@sha256:90e6dcb96860 Reason: Evidence added for the items #764 and #795 delivered; each named test run and passing on main **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 4 items resolved) computes to Implemented` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/harness_hook_failure_integration.rs#without_a_working_binary_every_configuration_lets_the_edit_through_with_the_not_run_report@sha256:dd0002c51dd2 Reason: Evidence for item 1: the editor hook's fallback test, located in harness_hook_failure_integration.rs **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `AGENTS.md` 90e6dcb96860 -> 6afbde0bd5ee. Reason: AGENTS.md: 'A record's Status: who sets it' and 'Who accepts a record, and the accepted risk' say an agent may move an ADR or RFC to a decided status when the maintainer has asked for it (ADR-89 and ADR-102 amendments of 2026-12-11), authority is described as gating the protected paths only, and the accepted-risk list drops a Bash command writing a status; every other section and the harness block are unchanged, so each milestone's claim about this file still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `AGENTS.md` 6afbde0bd5ee -> f93d46e4427c. Reason: AGENTS.md: the sentence saying the type gates and the acceptance guardrail still refuse or ask until the maintainer applies the configuration change is replaced by the current truth (no adr or rfc type gate, acceptance off, authority gates only the protected paths), since #840 applies that change; no other line changes **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `AGENTS.md` f93d46e4427c -> 343e598557e0. Reason: AGENTS.md gained one accepted-risk bullet (BUG-289): under the protected-paths default on_unjudged allow, an agent's edit-tool write to the configuration, an authority path or a harness file is not refused while .urzua/config.yaml fails to load; nothing else changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `AGENTS.md` 343e598557e0 -> 5e07c425e5d7. Reason: AGENTS.md gained one section, 'The agent harness is frozen while it moves out' (ADR-109), and nothing else changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
