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

- A flag, and a configuration default for it, selects the compact form: status, counts of files and findings by severity, the findings themselves, notices as counts by kind with one example each, suppressed findings as counts (`MILE-209`), and the next action, shown by a test that the compact report of a clean run in a freshly initialised repository is under a stated size. — evidence: test:rust/crates/urzua-cli/tests/check_compact_form_integration.rs@sha256:dd2cc16b1d203548c98b2fcb99fc2df07d8f49638ab3e10a905fc4e98752e6c7
- The full form remains available and unchanged in shape, and the compact form says how to get it. — evidence: test:rust/crates/urzua-cli/tests/check_compact_form_integration.rs@sha256:dd2cc16b1d203548c98b2fcb99fc2df07d8f49638ab3e10a905fc4e98752e6c7, test:rust/crates/urzua-cli/tests/golden_output_integration.rs@sha256:a9e41ca80d010351e16bf67118fc0fb0a48d6b2e5dc23ad7c9ee9c58b9f05199
- Rules that are not enabled appear in the compact form as one count. — evidence: test:rust/crates/urzua-cli/tests/check_compact_form_integration.rs@sha256:dd2cc16b1d203548c98b2fcb99fc2df07d8f49638ab3e10a905fc4e98752e6c7
- The hooks and the agent harness use the compact form where they print a report. — evidence: test:rust/crates/urzua-cli/tests/hooks_blocking_report_integration.rs@sha256:de892092034127915362b47173cde0cb7a6248aa3caa83386dc716b25d6b9f66, code:rust/crates/urzua-cli/src/harness/record.rs@sha256:bf2f775dc4c60ff162c4c11b6653491911a243e6f7d94c77182aa1a18be5cb13

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-16 | Initial record, `Status: Planned`. **Why:** Reported on 2026-11-16 by an agent setting up a new adopting repository on release 0.4.6, relayed at the maintainer's request; checked against the code the same day. | **structural** |
> | 2027-01-01 | `Status: InProgress`. The first three items are built and cite their test: `check --form compact`, `check.form` in the configuration, and the compact report. The fourth is open. The harness's own commands that print a `check` report (`urzua harness record`) ask for the compact form; the git hooks do not yet. **Why:** the git hook prints no report on `main`; the change that makes it print one is a separate pull request, which asks for the compact form. | **structural** |
> | 2027-01-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/check_compact_form_integration.rs@sha256:dd2cc16b1d20, test:rust/crates/urzua-cli/tests/golden_output_integration.rs@sha256:a9e41ca80d01 Reason: the tests cited cover the compact form's size, its keys, the counts and the unchanged full form **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-01 | `Status: Done`. The fourth item is built: `urzua hooks run` asks `check` for the compact form for a refusal and for `print_success`, shown by a test, and `urzua harness record` passes the same argument, which only the code shows. **Why:** the git hook prints the check's report since `MILE-368`'s change, in the same pull request. | **structural** |
> | 2027-01-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/hooks_blocking_report_integration.rs@sha256:de8920920341, code:rust/crates/urzua-cli/src/harness/record.rs@sha256:bf2f775dc4c6 Reason: the hook test reads the compact report and bounds a refusal's size; harness record passes --form compact **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
