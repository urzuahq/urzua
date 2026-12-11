---
Stable-Id: 01M9E6WMM15Z7P87P7H0XD48HJ
Status: Done
Phase: '1'
Track: roadmap
Implements: ADR-82
Blocked-on: —
---
# 415 — urzua roadmap --serve and board --serve read records at a git ref with --ref

## What

`urzua roadmap` and `urzua board` take `--ref <rev>`: they read the records and the configuration
from git objects at that revision instead of the working tree, and under `--serve` they resolve the
revision again on every request. urzua never fetches; a fetch run outside it moves the ref.

## Why

On 2026-12-09 central served this repository's roadmap from a checkout that changes only when
someone pulls it, and asked (relayed to this domain, 2026-12-09): "can `urzua roadmap --serve`
follow the remote itself (fetch the default branch on an interval, or a --ref option), so no one
has to pull? That's general for any adopter too." Reading at a revision already exists for
`check --at`; fetching inside urzua would give a read-only, offline tool a network side effect, so
the fetch stays outside it and `--ref origin/main` follows whatever the last fetch brought.

## Done means

- `urzua roadmap --ref <rev>` and `urzua board --ref <rev>` report the records and configuration at that revision, not the working tree: a record changed only in the working tree does not appear in their output, and an integration test shows it. — evidence: code:rust/crates/urzua-cli/src/commands/at_ref.rs@sha256:cb5f389624013a42cf387f85bdca15e26e0f0b8c8f9dcd6b5d570a8a8204dbb4, test:rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#roadmap_ref_reports_the_revision_not_the_working_tree@sha256:a686c38c4bb591b3f876ba2b8cf3422d4a92efc9363b305d204c7b2a50eacab7, test:rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#board_and_the_roadmap_page_written_at_a_revision_hold_its_records@sha256:f4c2cab831de4c6857e6b0df93dec5c9043b67573e86698d409945810b870c68
- Under `--serve`, each request resolves `<rev>` again: a test that moves the ref between two requests sees the second request report the moved revision's records. — evidence: code:rust/crates/urzua-cli/src/commands/at_ref.rs@sha256:cb5f389624013a42cf387f85bdca15e26e0f0b8c8f9dcd6b5d570a8a8204dbb4, test:rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#a_served_roadmap_resolves_the_revision_again_on_every_request@sha256:6d8adc51176f6e80ab89839f8572aafd499fdc404d0f3ab4fd10c0f5d74357d7, test:rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#a_served_board_resolves_the_revision_again_on_every_request@sha256:284133c437e8430c134442d842d65e6c3045ed892d51265d7b955fa61eddb1ea
- A `<rev>` that does not resolve is an error naming it, not an empty roadmap; the JSON names the revision and the commit it resolved to. — evidence: test:rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#a_revision_that_does_not_resolve_is_an_error_naming_it@sha256:64a8122a1bc8a9d2992a015b532ee7c2f2dc1fb582b7740cff5a28e3b2583398, test:rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#roadmap_ref_reports_the_revision_not_the_working_tree@sha256:a686c38c4bb591b3f876ba2b8cf3422d4a92efc9363b305d204c7b2a50eacab7
- `docs/reference` documents `--ref` with an example that pairs `--ref origin/main` with a scheduled `git fetch` run outside urzua. — evidence: spec:docs/reference/commands.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Planned`. **Why:** central's request of 2026-12-09, quoted in Why, answered by this domain with `--ref` and a fetch outside urzua. | **structural** |
> | 2026-12-10 | Built: `roadmap --ref` and `board --ref` (file and `--serve`) through `at_ref.rs`, `roadmap_ref_integration.rs`, and the `--ref` section of `docs/reference/commands.md`. **Why:** every Done means item has evidence. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 6 locators pinned, 1 file-level, 5 scoped. Evidence: rust/crates/urzua-cli/src/commands/at_ref.rs@sha256:99b1e55e2ab5, rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#roadmap_ref_reports_the_revision_not_the_working_tree@sha256:3fde5cb405a9, rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#board_and_the_roadmap_page_written_at_a_revision_hold_its_records@sha256:f4c2cab831de, rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#a_served_roadmap_resolves_the_revision_again_on_every_request@sha256:6d8adc51176f, rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#a_served_board_resolves_the_revision_again_on_every_request@sha256:284133c437e8, rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#a_revision_that_does_not_resolve_is_an_error_naming_it@sha256:64a8122a1bc8 Reason: Pinned the --ref reader, its tests and the commands reference, each read against its item **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (4 of 4 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/roadmap_ref_integration.rs#roadmap_ref_reports_the_revision_not_the_working_tree` (lines 92-117) 3fde5cb405a9 -> a686c38c4bb5. Reason: rustfmt reflowed the test file after it was first pinned; no behaviour change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/at_ref.rs` 99b1e55e2ab5 -> cb5f38962401. Reason: at_ref.rs gained require_config: a revision with no .urzua/config.yaml now fails with 'revision <rev> has no .urzua/config.yaml' instead of the deleted checkout path; resolution and checkout logic unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
