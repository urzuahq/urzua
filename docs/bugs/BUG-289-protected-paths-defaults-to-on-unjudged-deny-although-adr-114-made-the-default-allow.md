---
Stable-Id: 01M9VGE9N16RTCK6R20X8SJV73
Status: Fixed
Found-in: 'reading the engine against ADR-114 item 2, after a question on on_unjudged, 2026-12-15'
Realized-by: test:rust/crates/urzua-core/src/harness.rs#on_unjudged_defaults_by_guardrail@sha256:0f8a9625c373cb85327a79b62b5d8b1dc8cc65ef88cf76091c4463ea2fbdd9ff, test:rust/crates/urzua-cli/tests/harness_hook_failure_integration.rs#an_answer_with_an_unknown_verdict_word_is_an_unjudged_edit_not_a_silent_allow@sha256:cfdf9404ab00e6a8332ea78f710b182acf40f65cfb190c9c8031875aa10798d8, test:rust/crates/urzua-cli/src/harness/run/unjudged.rs#a_configuration_is_open_only_when_it_parses_and_says_so@sha256:e54cc759e32d738fb8ad19523ea2210d133bafdf143d882d6375271ddb5ae983, test:rust/crates/urzua-cli/tests/harness_hook_failure_integration.rs#protected_paths_with_no_on_unjudged_lets_an_unknown_verdict_through_with_a_report@sha256:b44aba1fd3583826b2822f6bf927f5b597be916e97b49b1827bb1bc42e176515, test:rust/crates/urzua-cli/tests/harness_hardening_integration.rs#the_engine_lets_an_unplaceable_edit_through_with_a_report_when_protected_paths_sets_no_on_unjudged@sha256:e3f7014e8cab5021b2d4ecb04585b883f01ef5b6204a3d14cbbcd40d27e1a434, test:rust/crates/urzua-cli/tests/harness_hardening_integration.rs#an_unreadable_payload_is_let_through_with_a_report_when_protected_paths_sets_no_on_unjudged@sha256:a8d850cd2589d845c02a6f501f15a19d7242d98cb1854af8646384356b424836, test:rust/crates/urzua-core/src/harness.rs#protected_paths_on_unjudged_deny_overrides_its_allow_default@sha256:1a3ee3ef50b4a0f06a68602eb58bfa1242e37d4ed36696aaa184b73a6d6fa40d
Implements:
---
# 289 — protected-paths defaults to on_unjudged deny although ADR-114 made the default allow

## What was wrong

`ADR-114` (Accepted) item 2 is headed "`on_unjudged` defaults to allow for edits, and to deny for a gated
status move", and says "`protected-paths` changes to `on_unjudged: allow` with a report". Its Context
names the same re-weighing: "the default becomes report-and-allow for edits, and stays deny for a move to
a gated status". `ADR-89`'s amendment of 2026-12-09 repeats it.

The engine still defaults `protected-paths` to deny:

- `rust/crates/urzua-core/src/harness.rs`, `GUARDRAILS`: `protected-paths` has
  `default_on_unjudged: OnUnjudged::Deny`, and the test `on_unjudged_defaults_by_guardrail` asserts it.
- `rust/crates/urzua-cli/src/harness/run/unjudged.rs`, `open`: the hook's fallback when the engine gives
  no verdict reads an unset `on_unjudged` on `protected-paths` as deny (`rule("protected-paths", false)`).
- `SPEC-3` still documents `deny` as the default for `acceptance` and `protected-paths`.

A repository that enables `protected-paths` without writing `on_unjudged` therefore gets an agent's
unjudged edit refused, which `ADR-114` decided against. This repository is not affected only because its
own `.urzua/config.yaml` sets `on_unjudged: allow` explicitly, which is how the change was delivered.

## Why nothing caught it

`ADR-114`'s Consequences list the configuration change (`on_unjudged` for `protected-paths` in this
repository's `.urzua/config.yaml`) but not the engine default, so the delivery changed the one
configuration that was read and left the default. No test pins the default to a decision, and this
repository's explicit setting hides the default from every check run here.

The engine was wrong, and the fix is the engine: decision 3813 (the maintainer in chat, 2026-12-15:
"Yeah, I think we should have permissive by default, and they can opt in for more strictness."), superseding decision 3778, sets
permissive by default in the agent loop and strict at the merge gate. `GUARDRAILS` gives `protected-paths`
`default_on_unjudged: OnUnjudged::Allow`; the hook's fallback reads an unset `on_unjudged` on it as allow,
while a value that is neither `allow` nor `deny`, or a configuration it cannot read, still refuses; the raw
reading of a configuration that does not load follows the same default; and `SPEC-3` documents it. A
repository opts in to refusal with `on_unjudged: deny`. `ADR-114` and `ADR-89` each gain a second amendment
of 2026-12-15, superseding the first, recording the principle. The tests in `Realized-by` pin the default, the opt-in `deny`, the
fallback and the engine path, and each new one failed on the old default.

## References

- `ADR-114` item 2, and the `ADR-89` amendment of 2026-12-09.
- `rust/crates/urzua-core/src/harness.rs` (`GUARDRAILS`, `on_unjudged_defaults_by_guardrail`).
- `rust/crates/urzua-cli/src/harness/run/unjudged.rs` (`open`).
- `SPEC-3`, the `guardrails` entry under `harness`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Filed `Open`. **Why:** central asked for the `ADR-114` item 2 discrepancy to be checked and filed as a bug if the record or the engine is wrong; the engine is. | **structural** |
> | 2026-12-15 | Fixed in the record, not the engine: decision 3778, answer a ("Fine, let's default a deny, and then you can override that in the config."); `ADR-114` and `ADR-89` amended, a test pins the `allow` override, and `Realized-by` names the tests. **Why:** central's relay of decision 3778, verified on the status page. | **structural** |
> | 2026-12-15 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-core/src/harness.rs#on_unjudged_defaults_by_guardrail@sha256:e545c9127518, test:rust/crates/urzua-core/src/harness.rs#protected_paths_on_unjudged_allow_overrides_its_deny_default@sha256:2e9daf400c79, test:rust/crates/urzua-cli/tests/harness_hook_failure_integration.rs#an_answer_with_an_unknown_verdict_word_is_an_unjudged_edit_not_a_silent_allow@sha256:cfdf9404ab00 Reason: on_unjudged_defaults_by_guardrail pins protected-paths' deny default, protected_paths_on_unjudged_allow_overrides_its_deny_default pins the allow override (each observed failing with the code it covers broken), and the hook-failure test pins both in the fallback **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-15 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-15 | Fixed in the engine, superseding the row above that fixed it in the record: decision 3813 ("Yeah, I think we should have permissive by default, and they can opt in for more strictness."), superseding decision 3778. `protected-paths` defaults to `on_unjudged: allow`, `ADR-114` and `ADR-89` amendments rewritten, and `Realized-by` names the tests of the default, the opt-in `deny`, the fallback and the engine path. **Why:** the maintainer's decision 3813. | **structural** |
> | 2026-12-15 | Pin moved to another locator (attested by beauwilliams, identity: gh-verified, actor: agent): `test:rust/crates/urzua-core/src/harness.rs#protected_paths_on_unjudged_allow_overrides_its_deny_default`@sha256:2e9daf400c7991bccc014e49a24676b33c9ede1497432dfb8db40050359ea9c8 -> `test:rust/crates/urzua-core/src/harness.rs#protected_paths_on_unjudged_deny_overrides_its_allow_default`@sha256:1a3ee3ef50b4a0f06a68602eb58bfa1242e37d4ed36696aaa184b73a6d6fa40d. Reason: the core unit test pinning protected-paths' override now pins the opt-in deny over its allow default (BUG-289, decision 3813) **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/harness.rs#on_unjudged_defaults_by_guardrail` (lines 1097-1107) e545c9127518 -> 0f8a9625c373. Reason: on_unjudged_defaults_by_guardrail asserts protected-paths' default is Allow, not Deny (BUG-289, decision 3813); the other assertions are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 4 locators pinned, 0 file-level, 4 scoped. Evidence: test:rust/crates/urzua-cli/src/harness/run/unjudged.rs#a_configuration_is_open_only_when_it_parses_and_says_so@sha256:e54cc759e32d, test:rust/crates/urzua-cli/tests/harness_hook_failure_integration.rs#protected_paths_with_no_on_unjudged_lets_an_unknown_verdict_through_with_a_report@sha256:b44aba1fd358, test:rust/crates/urzua-cli/tests/harness_hardening_integration.rs#the_engine_lets_an_unplaceable_edit_through_with_a_report_when_protected_paths_sets_no_on_unjudged@sha256:e3f7014e8cab, test:rust/crates/urzua-cli/tests/harness_hardening_integration.rs#an_unreadable_payload_is_let_through_with_a_report_when_protected_paths_sets_no_on_unjudged@sha256:a8d850cd2589 Reason: pins the tests that protected-paths with no on_unjudged lets an unjudged edit through with a report: the fallback's reading (unjudged.rs unit), the hook with an unknown engine verdict, and the engine path for an unplaceable edit and an unreadable payload; each failed on the old deny default **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-15 | Pinned locator removed (attested by beauwilliams, identity: gh-verified, actor: agent): `test:rust/crates/urzua-core/src/harness.rs#protected_paths_on_unjudged_deny_overrides_its_allow_default`@sha256:1a3ee3ef50b4a0f06a68602eb58bfa1242e37d4ed36696aaa184b73a6d6fa40d. Reason: re-added as a first pin below so the row reads as a first pin against main, where the record had no evidence **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-core/src/harness.rs#protected_paths_on_unjudged_deny_overrides_its_allow_default@sha256:1a3ee3ef50b4 Reason: protected_paths_on_unjudged_deny_overrides_its_allow_default pins that on_unjudged: deny on protected-paths is honoured over its allow default (BUG-289, decision 3813) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
