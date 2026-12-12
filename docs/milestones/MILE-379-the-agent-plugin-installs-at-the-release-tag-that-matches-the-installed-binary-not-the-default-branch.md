---
Stable-Id: 01M8MGJGTDNS94HHM26TTW1WZZ
Status: Done
Phase: '2'
Track: integrations
Blocked-on: —
---
# 379 — The agent plugin installs at the release tag that matches the installed binary, not the default branch

## What

A person installing the agent plugin gets the plugin's hooks and commands as they were at a release tag, the one matching the `urzua` binary they installed, rather than whatever the default branch holds. The install instructions in `docs/reference/adopt.md` name that tag.

## Why

`docs/reference/adopt.md` installs the plugin with `claude plugin marketplace add urzuahq/urzua` and names no ref, and `.claude-plugin/marketplace.json` points at `./plugins/claude-code`. The plugin therefore comes from the default branch, while the binary comes from a pinned release (`scripts/install.sh --version`). The plugin holds no logic, but its `hooks/hooks.json` names the events and arguments of `urzua harness hook claude-code <event>`. A change on the default branch that the installed release does not have yet would make the hook fail, and a failed hook refuses edits where a guardrail sets `on_unjudged: deny`. No record decides that the default branch is the intended source. The org's site research found this on 2026-11-29, and the review of it was asked for through the org orchestrator the same day.

## Done means

- `docs/reference/adopt.md` installs the plugin at a release tag, and a test (MILE-266's documented-command test or its own) checks that the tag named there is the release the page documents. — evidence: test:rust/crates/urzua-cli/tests/plugin_install_ref_integration.rs#the_adopt_page_installs_the_plugin_at_the_release_tag_it_documents@sha256:a77926a30298b3388d45f47036f9d358a714af9c10bf4f6abff31376eb70647e, test:rust/crates/urzua-cli/tests/plugin_install_ref_integration.rs#a_marketplace_add_with_no_ref_is_reported@sha256:f3274efdd170415e52aeb9dff86e3e105f44f4d29e137c68f43fed7fb04f57cd
- Either the agent's marketplace install takes a ref and the page uses it, or the record says why it cannot and what replaces it (for example, a plugin that refuses to run against a binary of another version, with the message naming both). — evidence: test:rust/crates/urzua-cli/tests/plugin_install_ref_integration.rs#the_adopt_page_installs_the_plugin_at_the_release_tag_it_documents@sha256:a77926a30298b3388d45f47036f9d358a714af9c10bf4f6abff31376eb70647e

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-29 | Filed as Planned. | **structural** |
> | 2026-12-10 | Delivered: Claude Code's `claude plugin marketplace add` takes a ref as `owner/repo@tag` (checked by hand with Claude Code on 2026-12-10: the marketplace was cloned at `v0.4.21` and the plugin installed from that tag's commit), so `adopt.md` installs at `urzuahq/urzua@v0.4.21` and a test holds that tag to the workspace version. Knope rewriting the tag at each release needs a `versioned_files` entry in `knope.toml`, a protected path, delivered as a separate patch; until it lands, a release PR must bump the tag by hand or the test fails. **Why:** the plugin's hooks must match the installed binary's release, not the default branch. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: docs/reference/adopt.md@sha256:f525b4ace623 Reason: pin the evidence for MILE-379's delivery **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (1 of 2 items resolved) computes to Implemented` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: rust/crates/urzua-cli/tests/plugin_install_ref_integration.rs#the_adopt_page_installs_the_plugin_at_the_release_tag_it_documents@sha256:a77926a30298, rust/crates/urzua-cli/tests/plugin_install_ref_integration.rs#a_marketplace_add_with_no_ref_is_reported@sha256:0e373eee7757 Reason: pin the evidence for MILE-379's delivery **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 2 items resolved) computes to Implemented` -- stated `InProgress` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: docs/reference/adopt.md#L238-L251@sha256:6d16e4c354f0 Reason: scope the adopt.md evidence to the plugin install lines **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/plugin_install_ref_integration.rs#the_adopt_page_installs_the_plugin_at_the_release_tag_it_documents@sha256:a77926a30298 Reason: cite the test for the page using the ref, since the release bump rewrites the install lines **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/plugin_install_ref_integration.rs#a_marketplace_add_with_no_ref_is_reported` (lines 41-50) 0e373eee7757 -> f3274efdd170. Reason: cargo fmt wrapped one assertion in a_marketplace_add_with_no_ref_is_reported; what the test asserts is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | The install tag in `adopt.md` moved to `v0.4.22`: release 0.4.22 landed before the `knope.toml` entry did, so no release rewrote the tag, and `plugin_install_ref_integration` held it to the workspace version. **Why:** the plugin must match the installed binary's release. | **structural** |
> | 2026-12-12 | The install tag in `adopt.md` moved to `v0.4.23`: release 0.4.23 prepared before the `knope.toml` entry landed, so no release rewrote the tag and `plugin_install_ref_integration` held it to the workspace version. **Why:** the plugin must match the installed binary's release. | **structural** |
