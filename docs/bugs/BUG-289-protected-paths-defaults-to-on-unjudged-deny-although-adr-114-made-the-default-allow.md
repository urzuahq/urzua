---
Stable-Id: 01M9VGE9N16RTCK6R20X8SJV73
Status: Fixed
Found-in: 'reading the engine against ADR-114 item 2, after a question on on_unjudged, 2026-12-15'
Realized-by: test:rust/crates/urzua-core/src/harness.rs#on_unjudged_defaults_by_guardrail@sha256:e545c91275187d6617b09e8924edc8c1da923b2bd869fb6161ea898bdefa666c, test:rust/crates/urzua-core/src/harness.rs#protected_paths_on_unjudged_allow_overrides_its_deny_default@sha256:2e9daf400c7991bccc014e49a24676b33c9ede1497432dfb8db40050359ea9c8, test:rust/crates/urzua-cli/tests/harness_hook_failure_integration.rs#an_answer_with_an_unknown_verdict_word_is_an_unjudged_edit_not_a_silent_allow@sha256:cfdf9404ab00e6a8332ea78f710b182acf40f65cfb190c9c8031875aa10798d8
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

The record was wrong, not the engine: the maintainer kept the deny default (decision 3778, answer a; the
user in chat, 2026-12-15: "Fine, let's default a deny, and then you can override that in the config.").
`ADR-114` and `ADR-89` each gain an amendment of 2026-12-15 saying `protected-paths` defaults to
`on_unjudged: deny` and a repository may set `allow`. The engine, the hook fallback and `SPEC-3` are
unchanged. `protected_paths_on_unjudged_allow_overrides_its_deny_default` pins the override beside
`on_unjudged_defaults_by_guardrail`, which pins the default; the hook-failure test pins both in the
fallback.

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
