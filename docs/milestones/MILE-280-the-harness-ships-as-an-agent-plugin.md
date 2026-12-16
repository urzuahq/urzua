---
Stable-Id: 01M7GY8BQHCMJHNR6VJ18H4FG7
Status: InProgress
Phase: '2'
Track: integrations
Blocked-on: null
Priority: P3
---
# 280 — The harness ships as an agent plugin

## What

Publish the harness bundle as a plugin for the agents that have a plugin channel, and document how an organization force-enables it so a repository setting cannot switch it off.

## Why

The harness research of 2026-11-16 compared the hook, approval, sandbox and audit features that current coding agents document. Plugins are the common distribution channel, and several agents have a managed tier that can force a plugin's hooks on; a harness committed to the repository is the easiest to install and the easiest for an agent to edit.

## Done means

- A plugin installs the same hooks as `urzua harness install`, and `urzua harness status` recognises a plugin install. — evidence: test:rust/crates/urzua-cli/src/harness/hook/plugin_tests.rs#the_plugin_registers_what_the_install_does_but_with_the_timeout_at_the_top_of_its_range_because_it_cannot_read_the_repository@sha256:f4771bd0e34c09c1a77e5d30b2dac195db02df19efb8ee451292b8e84720b810, test:rust/crates/urzua-cli/tests/harness_binary_hook_integration.rs#status_says_which_registration_is_in_effect_and_never_claims_a_plugin_it_cannot_see@sha256:18deb3a4f5ab2a6b7e77cec4c0dc18069cfcd6c945fc44cc04a93ff6cd12dd72
- The agent harness page documents the managed, force-enabled setup for one agent, tested.
- The plugin and the bundle are built from one source, checked in CI. — evidence: test:rust/crates/urzua-cli/src/harness/hook/plugin_tests.rs#the_plugin_registers_what_the_install_does_but_with_the_timeout_at_the_top_of_its_range_because_it_cannot_read_the_repository@sha256:f4771bd0e34c09c1a77e5d30b2dac195db02df19efb8ee451292b8e84720b810

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-16 | Initial record, `Status: Planned`. **Why:** Filed from the harness research of 2026-11-16, which the maintainer asked for that day. | **structural** |
> | 2026-11-29 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: rust/crates/urzua-cli/src/harness/hook/plugin_tests.rs#the_plugin_registers_what_the_install_does_but_with_the_timeout_at_the_top_of_its_range_because_it_cannot_read_the_repository@sha256:f4771bd0e34c, rust/crates/urzua-cli/tests/harness_binary_hook_integration.rs#status_says_which_registration_is_in_effect_and_never_claims_a_plugin_it_cannot_see@sha256:5fe84c774d2d Reason: pull request 584 shipped the Claude Code plugin; plugin_tests.rs asserts the plugin's committed hooks and commands are generated from the bundle (one source, run in CI), and harness_binary_hook_integration.rs asserts urzua harness status reports a plugin registration **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-11-29 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 3 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-11-29 | Items 1 and 3 delivered by pull request 584, which shipped the Claude Code plugin (`.claude-plugin/marketplace.json`, `plugins/claude-code`) and its tests; evidence added to those items. Item 2, documenting a managed, force-enabled setup for one agent with a test, remains, so the milestone is partly delivered. **Why:** a review of the site research on 2026-11-29 found the record still Planned while the plugin ships in v0.4.17. | **structural** |
> | 2026-12-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/harness_binary_hook_integration.rs#status_says_which_registration_is_in_effect_and_never_claims_a_plugin_it_cannot_see` (lines 302-371) 5fe84c774d2d -> 93818838513e. Reason: Read the diffs. harness/mod.rs: doctor's harness-registration is warn, not ok, when only the repository's settings register the hooks while acceptance or protected-paths is on (BUG-246). harness_binary_hook_integration.rs: the registration test also asserts that doctor warning and that it clears once the plugin is enabled. Nothing else changed; the claims each record cites still hold **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/harness_binary_hook_integration.rs#status_says_which_registration_is_in_effect_and_never_claims_a_plugin_it_cannot_see` (lines 302-386) 93818838513e -> 18deb3a4f5ab. Reason: harness doctor warns when the agent plugin is enabled only in a project settings file, and the registration test asserts it **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
