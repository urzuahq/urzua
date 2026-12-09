---
Stable-Id: 01M7FW1M365CZ6MGA2EP81VDNC
Status: Done
Phase: '1'
Track: engine-extensibility
Blocked-on: null
---
# 254 — Record directories may be nested

## What

Let a record type's directory be recursive or a glob, so records can live in folders by year or by team without listing each.

## Why

the audit of 2026-11-15's extensibility experiments found that a record must sit directly in a listed directory; nested layouts work only by listing every folder under `extra_dirs`.

## Done means

- A type declared recursive discovers records in nested folders, and `urzua new` writes into a chosen one. — evidence: code:rust/crates/urzua-cli/src/discovery.rs@sha256:2828013c675d6c22195c917540e52c5af3ebc4c950bd745b0884d79c8bd0b18c, code:rust/crates/urzua-cli/src/commands/new.rs@sha256:050d28e49d39b5e68325b8a8bd4b2c315b98c7ec0e4ea5292902f1a133f970b8, test:rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs@sha256:73571f2a1feab8c89682cc91a9ca4f658bca219c112fa6511f79e9482816d34d
- Two records with the same number in different folders of one type are a duplicate finding. — evidence: test:rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs@sha256:73571f2a1feab8c89682cc91a9ca4f658bca219c112fa6511f79e9482816d34d
- A configuration that does not declare it behaves as before. — evidence: test:rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs@sha256:73571f2a1feab8c89682cc91a9ca4f658bca219c112fa6511f79e9482816d34d

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-07 | `Phase` moved from `'2'` to `'1'`. **Why:** the maintainer, relayed by the org orchestrator on 2026-12-07: "But shouldn't skill linting ship in phase one? ... So we just move it to the front of phase one". This supersedes the answer (b) given to decision 1132 on the org status page. `RFC-52` (skill linting) needs this. | **structural** |
> | 2026-12-07 | Delivered in #720: a type declaring `recursive: true` holds records in every folder beneath its directories (`RFC-35`'s proposed key; a glob in `dir` was not built), `urzua new --in <folder>` writes into a folder the type owns, one number in two folders is an `identity.collision`, and a recursive directory containing another declared directory is a load error. Each Done means item names its evidence. **Why:** the PR that delivers a milestone records its evidence and `Status: Done` (AGENTS.md); the maintainer reviews #720. | **structural** |
> | 2026-12-07 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/src/discovery.rs@sha256:3b72d05611eb, rust/crates/urzua-cli/src/commands/new.rs@sha256:2dffc5923c66, rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs@sha256:d92dd55cfbe3 Reason: First pins for MILE-254's evidence, delivered in #720: discovery.rs lists a recursive type's nested folders (files_in_record_dir), new.rs writes into a chosen folder (target_dir) and numbers across nested folders, and nested_record_dirs_integration.rs tests each Done means item (each observed red with the mechanism broken). **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 2dffc5923c66 -> 3e7ecf2fa336, `rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs` d92dd55cfbe3 -> 73571f2a1fea. Reason: Read the diff of each pinned file. new.rs: numbering reads every entry name again (entry_names), whatever its kind, so in a type without `recursive` a folder or link named like a record reserves its number as before #720; for a recursive type it also reads the names in real folders beneath. This corrects this PR's earlier re-pin reason 'Non-recursive numbering is unchanged', which was false: that version read only regular files. `--in` is refused when any component of the folder is a symbolic link. run() was split (type_and_folder, resolve_author) to stay within the function-length bound; behaviour unchanged. nested_record_dirs_integration.rs: the collision test asserts one finding per claimant, each naming both paths (the old contains() asserts were always true); three tests added: a folder or link reserving its number without recursive, --in through a symlink refused, the exclusion wording for a recursive type. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 3e7ecf2fa336 -> 8cd906c23e2a. Reason: new.rs: the three eprintln! copies of notices (a missing type directory or extra_dirs entry, a failed pull-ref fetch) are removed; each notice is still pushed to the report's notices, and numbering is unchanged (MILE-366) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/discovery.rs` 3b72d05611eb -> 2828013c675d. Reason: Each pinned file now reads only Realized-by locators of a built-in or declared category through locator::realized_by_evidence (MILE-405 review): graph.rs explain, fix.rs stale_pins and the re-baseline locator paths, discovery.rs judge_record drift, diff_scope.rs cited_locators, claim_expiry.rs current_locator_pins, pin_attestation.rs pins_of, embodiment.rs realized_by_locator_paths (takes the embodiment declaration); a locator of an unknown category is only locator-category-unknown. Behaviour for built-in categories is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/new.rs` 8cd906c23e2a -> 050d28e49d39. Reason: Read the diff of each pinned file. new.rs: run dispatches to run_numbered (the former body, unchanged apart from borrowing) or run_named for a type declaring identity {from: name}, which takes --name or a title-derived name, assigns no number and refuses a taken name; --name on a numbered type is refused; display_number is reported as before **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
