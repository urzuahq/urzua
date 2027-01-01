---
Stable-Id: 01M7KB94Y8JXS44KYVV2VB0MRZ
Status: Done
Phase: '1'
Track: discoverability
Blocked-on: null
Priority: P2
---
# 321 — check has a compact report

## What

Add a report form for `check` that carries the status, counts, findings, notices as counts by kind, and the next action, and leaves out per-rule detail unless asked.

## Why

A clean `check` of one record in a freshly initialised repository prints 549 lines (11.8 KB), 505 of them `rules_executed` entries and a third of those `not-enabled`. In this repository a clean run is 1,209 lines (53 KB): 793 lines of per-rule entries, 257 of notices, 130 of suppressed findings. The readers are agents paying for every line, and the reporting agent wrote a script to extract the five fields it needed. The only option that reduces the per-rule section is `--rules`. The compact form is still JSON for agents, not a human rendering.

## Done means

- A flag, and a configuration default for it, selects the compact form: status, counts of files and findings by severity, the findings themselves, notices as counts by kind with one example each, suppressed findings as counts (`MILE-209`), and the next action, shown by a test that the compact report of a clean run in a freshly initialised repository is under a stated size. — evidence: test:rust/crates/urzua-cli/tests/check_compact_form_integration.rs@sha256:2b83d3bc944633bc6432d4513991619c954aa5b82e9844be9c9f6411c7aee1ff
- The full form remains available and unchanged in shape, and the compact form says how to get it. — evidence: test:rust/crates/urzua-cli/tests/check_compact_form_integration.rs@sha256:2b83d3bc944633bc6432d4513991619c954aa5b82e9844be9c9f6411c7aee1ff, test:rust/crates/urzua-cli/tests/golden_output_integration.rs@sha256:a9e41ca80d010351e16bf67118fc0fb0a48d6b2e5dc23ad7c9ee9c58b9f05199
- Rules that are not enabled appear in the compact form as one count. — evidence: test:rust/crates/urzua-cli/tests/check_compact_form_integration.rs@sha256:2b83d3bc944633bc6432d4513991619c954aa5b82e9844be9c9f6411c7aee1ff
- The hooks and the agent harness use the compact form where they print a report. — evidence: test:rust/crates/urzua-cli/tests/hooks_blocking_report_integration.rs@sha256:5d8d49995aaded9d6a51803bfd82da1e26bb7b4925b57eb9c8b214fd46949617, code:rust/crates/urzua-cli/src/harness/record.rs@sha256:1ad803bd49aa6b4253da2db43f7b2753b991691f21480e25d19a7df073726594

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-16 | Initial record, `Status: Planned`. **Why:** Reported on 2026-11-16 by an agent setting up a new adopting repository on release 0.4.6, relayed at the maintainer's request; checked against the code the same day. | **structural** |
> | 2027-01-01 | `Status: InProgress`. The first three items are built and cite their test: `check --form compact`, `check.form` in the configuration, and the compact report. The fourth is open. The harness's own commands that print a `check` report (`urzua harness record`) ask for the compact form; the git hooks do not yet. **Why:** the git hook prints no report on `main`; the change that makes it print one is a separate pull request, which asks for the compact form. | **structural** |
> | 2027-01-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/check_compact_form_integration.rs@sha256:dd2cc16b1d20, test:rust/crates/urzua-cli/tests/golden_output_integration.rs@sha256:a9e41ca80d01 Reason: the tests cited cover the compact form's size, its keys, the counts and the unchanged full form **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_compact_form_integration.rs` dd2cc16b1d20 -> e4682c84d098. Reason: the compact check report counts what rules could not judge and names every field of the full report, and every report is printed through one function that escapes U+0085, U+2028 and U+2029; the cited behaviour is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | `Status: Done`. The fourth item is built: `urzua hooks run` asks `check` for the compact form for a refusal and for `print_success`, shown by a test, and `urzua harness record` passes the same argument, which only the code shows. **Why:** the git hook prints the check's report since `MILE-368`'s change, in the same pull request. | **structural** |
> | 2027-01-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/hooks_blocking_report_integration.rs@sha256:de8920920341, code:rust/crates/urzua-cli/src/harness/record.rs@sha256:bf2f775dc4c6 Reason: the hook test reads the compact report and bounds a refusal's size; harness record passes --form compact **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_compact_form_integration.rs` dd2cc16b1d20 -> e4682c84d098, `rust/crates/urzua-cli/tests/hooks_blocking_report_integration.rs` de8920920341 -> 5d8d49995aad, `rust/crates/urzua-cli/src/harness/record.rs` bf2f775dc4c6 -> 28f26c6ce2d3. Reason: the compact check report counts what rules could not judge, every report is printed through one function that escapes U+0085, U+2028 and U+2029, and the lines a git hook prints are escaped the same way, with a test; the cited behaviour is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/harness/record.rs` 28f26c6ce2d3 -> 1ad803bd49aa. Reason: harness/record.rs: the drafting snapshot is written with write_own, never through a link; the steps and their checks are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_compact_form_integration.rs` e4682c84d098 -> 2b83d3bc9446. Reason: check_compact_form_integration.rs: the fresh-repository test fills in Deciders, which a new repository now holds as an error when blank; the exit code and the size limit are unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
