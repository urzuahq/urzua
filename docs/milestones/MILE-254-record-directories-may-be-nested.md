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

- A type declared recursive discovers records in nested folders, and `urzua new` writes into a chosen one. — evidence: code:rust/crates/urzua-cli/src/discovery.rs@sha256:3b72d05611eb1caa9e70f92cc40fa68f53a3be6974e66c9f8406973717b825c9, code:rust/crates/urzua-cli/src/commands/new.rs@sha256:2dffc5923c667414258b34e0855b5d4fd9d2d6f6a9b70dd19b5b1d805c1cb4ed, test:rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs@sha256:d92dd55cfbe3cf1d134ca38cbfb50cf2bf0272db118c973ce411d4114e1c749c
- Two records with the same number in different folders of one type are a duplicate finding. — evidence: test:rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs@sha256:d92dd55cfbe3cf1d134ca38cbfb50cf2bf0272db118c973ce411d4114e1c749c
- A configuration that does not declare it behaves as before. — evidence: test:rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs@sha256:d92dd55cfbe3cf1d134ca38cbfb50cf2bf0272db118c973ce411d4114e1c749c

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-07 | `Phase` moved from `'2'` to `'1'`. **Why:** the maintainer, relayed by the org orchestrator on 2026-12-07: "But shouldn't skill linting ship in phase one? ... So we just move it to the front of phase one". This supersedes the answer (b) given to decision 1132 on the org status page. `RFC-52` (skill linting) needs this. | **structural** |
> | 2026-12-07 | Delivered in #720: a type declaring `recursive: true` holds records in every folder beneath its directories (`RFC-35`'s proposed key; a glob in `dir` was not built), `urzua new --in <folder>` writes into a folder the type owns, one number in two folders is an `identity.collision`, and a recursive directory containing another declared directory is a load error. Each Done means item names its evidence. **Why:** the PR that delivers a milestone records its evidence and `Status: Done` (AGENTS.md); the maintainer reviews #720. | **structural** |
> | 2026-12-07 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/src/discovery.rs@sha256:3b72d05611eb, rust/crates/urzua-cli/src/commands/new.rs@sha256:2dffc5923c66, rust/crates/urzua-cli/tests/nested_record_dirs_integration.rs@sha256:d92dd55cfbe3 Reason: First pins for MILE-254's evidence, delivered in #720: discovery.rs lists a recursive type's nested folders (files_in_record_dir), new.rs writes into a chosen folder (target_dir) and numbers across nested folders, and nested_record_dirs_integration.rs tests each Done means item (each observed red with the mechanism broken). **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
