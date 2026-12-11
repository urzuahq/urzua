---
Stable-Id: 01M7QDN6J3ZZ1N1BSTFA5G0427
Status: Done
Phase: '1'
Track: discoverability
Blocked-on:
---
# 346 — An unknown config key error says a newer urzua may understand it and names the running version

## What

When the configuration carries a key the running binary does not know, the error says that a newer urzua may understand the key and names the version that is running, with the key and its location.

## Why

Today the error is only `unknown field <key>` with the list of expected fields. On 2026-11-18 the released 0.4.10 gave that message for `export`, a key the next version adds; nothing in it says the cause may be an older binary. Any adopting repository where one person or one CI job is a release behind the config meets this, and the reader cannot tell a misspelt key from a key that is newer than their binary.

## Done means

- Loading a config with an unknown top-level key or an unknown key inside a known section reports the key, the running version, and a sentence that a newer urzua may understand it; shown by a test on the error text and on the JSON error object. Where the YAML reader gives a line for the key the error carries it; the record does not promise a line the reader cannot give. — evidence: test:rust/crates/urzua-core/src/config.rs#an_unknown_top_level_key_says_a_newer_urzua_may_understand_it@sha256:fad6296b7db399d4ceb80b882845898ffc6d0d82d4cc2f55692a76d1b5e0cddf, test:rust/crates/urzua-core/src/config.rs#an_unknown_key_inside_a_section_says_a_newer_urzua_may_understand_it@sha256:602a92e859bd7188e47405e1bb79a0d9d4b394625d65db9024634270827309a0, test:rust/crates/urzua-cli/tests/harness_integration.rs#an_unknown_config_key_says_a_newer_urzua_may_understand_it_in_check_and_in_the_hook@sha256:16005e3c67d91baffd0cdd1461524ff6ea68dd2862dcd77e200bbfe7e9742c63, code:rust/crates/urzua-core/src/config.rs@sha256:887626256b2671dc52dbdbda6e292e76903069513606d190d250eadd1fb118ec
- The error says how to see the installed version and where releases are listed. A config error is not a finding and carries no suggested action today, so this is either a sentence in the message or a field added to the error object, and a test shows whichever it is. — evidence: test:rust/crates/urzua-core/src/config.rs#an_unknown_top_level_key_says_a_newer_urzua_may_understand_it@sha256:fad6296b7db399d4ceb80b882845898ffc6d0d82d4cc2f55692a76d1b5e0cddf, test:rust/crates/urzua-cli/tests/harness_integration.rs#an_unknown_config_key_says_a_newer_urzua_may_understand_it_in_check_and_in_the_hook@sha256:16005e3c67d91baffd0cdd1461524ff6ea68dd2862dcd77e200bbfe7e9742c63, code:rust/crates/urzua-core/src/config.rs@sha256:887626256b2671dc52dbdbda6e292e76903069513606d190d250eadd1fb118ec
- A misspelt key that is close to a known one still gets the existing expected-fields help, shown by a test. — evidence: test:rust/crates/urzua-core/src/config.rs#a_misspelt_key_still_gets_the_expected_fields_help@sha256:8dac02572f33ff2a9d8ed50c63ccddc951b02d2412922339c3395c5199b2d3bf, code:rust/crates/urzua-core/src/config.rs@sha256:887626256b2671dc52dbdbda6e292e76903069513606d190d250eadd1fb118ec
- The hook command's output for a config the binary cannot load carries the same sentence, shown by a harness hook test. — evidence: test:rust/crates/urzua-cli/tests/harness_integration.rs#an_unknown_config_key_says_a_newer_urzua_may_understand_it_in_check_and_in_the_hook@sha256:16005e3c67d91baffd0cdd1461524ff6ea68dd2862dcd77e200bbfe7e9742c63

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-18 | Initial record, `Status: Planned`. **Why:** the released 0.4.10 answered a config key added on main with only `unknown field export` on 2026-11-18. | **structural** |
> | 2026-12-10 | Delivered: the config error for an unknown key appends a sentence naming the key, the running version, `urzua --version` and the releases page, in the message itself (no new error field); the harness hook verdict carries the same message. **Why:** all four items have test evidence. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 1 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/harness_integration.rs#an_unknown_config_key_says_a_newer_urzua_may_understand_it_in_check_and_in_the_hook@sha256:16005e3c67d9, rust/crates/urzua-core/src/config.rs@sha256:918d45fd8d06 Reason: Pinned the config error hint and the tests proving the unknown-key sentence in check and in the hook verdict **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (1 of 4 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: rust/crates/urzua-core/src/config.rs#an_unknown_top_level_key_says_a_newer_urzua_may_understand_it@sha256:fad6296b7db3, rust/crates/urzua-core/src/config.rs#an_unknown_key_inside_a_section_says_a_newer_urzua_may_understand_it@sha256:602a92e859bd, rust/crates/urzua-core/src/config.rs#a_misspelt_key_still_gets_the_expected_fields_help@sha256:8dac02572f33 Reason: Pinned the config error hint and the tests proving the unknown-key sentence in check and in the hook verdict **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (4 of 4 items resolved) computes to Verified` -- stated `InProgress` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 918d45fd8d06 -> 5dca4eb6a2a6. Reason: MILE-234 read the diff of each pinned file: config.rs: gained the WaiveDecl and MigrateDecl keys, new.stale_lock_seconds, their load checks and tests; no existing key changed. The pinned claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 5dca4eb6a2a6 -> 04e8ccbd5a87. Reason: MILE-234 read the diff of config.rs: it gained the WaiveDecl and MigrateDecl keys, new.stale_lock_seconds, a ceiling of 200 on waive.title_max_chars and their load checks and tests; no existing key changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/config.rs` 04e8ccbd5a87 -> 887626256b26. Reason: MILE-234 read the diff of config.rs: a comment on the title ceiling only, plus the merge of main; nothing this record cites changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
