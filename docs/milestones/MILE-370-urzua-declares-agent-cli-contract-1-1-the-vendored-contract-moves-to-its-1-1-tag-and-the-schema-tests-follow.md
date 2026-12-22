---
Stable-Id: 01M85PWE8NAM86Y5ME164DMBN4
Status: Planned
Phase: '1'
Track: integrations
Implements: ADR-114
Depends-on: MILE-359, MILE-365, MILE-366, MILE-367, MILE-368, MILE-369, ADR-114
Blocked-on: —
Priority: P3
---
# 370 — urzua declares agent CLI contract 1.1: the vendored contract moves to its 1.1 tag and the schema tests follow

## What

urzua prints `contract_version` `"1.1"` in `describe`: the vendored contract fixtures move to the contract's final 1.1 tag (`rust/crates/urzua-cli/tests/fixtures/agent-cli-contract/VERSION` and the schemas and `SHA256SUMS`), `agent_cli_contract_integration.rs` validates against them, and a changeset says what an adopter gets.

## Why

Contract 1.1 (the published agent CLI contract's RFC-4) is taken whole: urzua prints `contract_version` `"1.1"` only when every piece below is delivered (this milestone). The contract's 1.1 tag waits for both tools to pass the runner against a release candidate (RFC-4 section 10), which `MILE-369` vendors, so this is last: it moves the vendored copy from that candidate to the final tag. It is the only milestone that changes the claim urzua makes; the others change behaviour. The vendored schemas are re-pinned only after reading the diff of the pinned test and fixture (`AGENTS.md`, "Re-pinning evidence"), and each re-pin is listed in the PR body.

## Done means

- `VERSION` names the 1.1 tag and its commit, the vendored schemas and `SHA256SUMS` are byte-identical to that tag, and `describe` prints `contract_version` `"1.1"`. — waived: superseded-by-decision (ADR-114) -- ADR-114, accepted by the maintainer on 2026-12-09 (task 2348), has urzua conform to contract 1.3, whose RFC-9 lets it declare a report-only hook, and claim no earlier version; the 1.3 item below replaces this one
- `agent_cli_contract_integration.rs` validates `check`'s report, a `not-run` report, a report with a placeholder and `describe` against the 1.1 schemas, and the tests fail against a report missing `next_action_argv`.
- `MILE-359`, `MILE-365`, `MILE-366`, `MILE-367`, `MILE-368` and `MILE-369` are `Done` with evidence in the same or earlier PRs (a milestone is not set `Done` here by assertion). — waived: superseded-by-decision (ADR-114) -- ADR-114 (accepted 2026-12-09, task 2348) reverses MILE-368's fail-closed hooks, whose remaining items are the maintainer's call; this milestone no longer waits on MILE-368 being Done
- A changeset (minor) in `.changeset/` carries `closes:` for the records the PR closes and says in a sentence each that a hook now blocks without the binary, `hooks.on_not_run` is gone, `error_kind` and the argument forms exist, and `describe` declares inputs. — waived: superseded-by-decision (ADR-114) -- ADR-114 (accepted 2026-12-09, task 2348): a hook that cannot run urzua reports instead of blocking, so the changeset cannot say a hook blocks without the binary; the 1.3 item below says what it reports
- `describe` prints `contract_version` `"1.3"` and declares `cannot_run: report` for each exempt hook command, `VERSION` and the vendored schemas match the contract's 1.3 tag, and a changeset says a hook that cannot run urzua reports and lets the action through (`ADR-114`).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-24 | Filed as planned work: nothing built, no evidence yet. It is one piece of conforming to the published agent CLI contract 1.1, whose RFC-4 the maintainer accepted: "I accept RFC, and yes allow option can be outside rule" (the contract's RFC-4, revision row of 2026-11-24). | **substantive** |
> | 2026-11-27 | Partly delivered: `VERSION` names the contract's `v1.1.0` tag at `9e35d452`, and the vendored schemas and `SHA256SUMS` are byte-identical to that tag (unchanged since `v1.1.0-rc.4`). The contract's runner passes against urzua's main at `c72d0082` with `--require-run` (12 of 14 commands exercised). What remains: `describe` still prints `contract_version` `"1.0"` until MILE-359, MILE-366, MILE-368 and MILE-369 are `Done`, and the test and changeset items. Status stays `Planned`. | **structural** |
> | 2026-12-09 | Waits on `ADR-114` (`Proposed`), added to `Depends-on`. If it is accepted, this milestone targets agent CLI contract 1.3, the version whose RFC-9 (Draft) lets urzua declare `cannot_run: report` for its exempt hook commands, in place of 1.1, and any item that assumes a hook blocks without the binary is waived citing `ADR-114`. Items are unchanged until then. `Status` stays `Planned`. **Why:** central's relay of 2026-12-09: "edit ADR-114 to cite it, re-scope MILE-369/370". | **structural** |
> | 2026-12-09 | Re-scoped to contract 1.3: items 1, 3 and 4 waived `superseded-by-decision (ADR-114)`, their text kept, and one item added for 1.3. `Status` stays `Planned`. **Why:** `ADR-114` accepted by the maintainer on 2026-12-09 (status page task 2348, ff03e31); its Consequences: "`MILE-369` and `MILE-370` (contract conformance and 1.1) move to contract 1.3 and wait on RFC-9's acceptance (item 5). Their items that assume a blocking hook are waived, citing this ADR, once it is `Accepted`." | **substantive** |
> | 2026-12-21 | Partly delivered: `VERSION` names the contract's `v1.3.0-rc.1` tag at `6252d39f`, and the vendored `schemas/` are copied verbatim from it (thirteen schemas and `SHA256SUMS`; the four judge schemas that sat in `judge/` now come from `schemas/`, where the contract ships them). Against `v1.1.0` only `describe.schema.json` changed, gaining optional `cannot_run` and `queries` keys on a command; `policy-report` and `verification` are new. `agent_cli_contract_integration.rs` passes, and `make conform` passes with `--require-run` (11 of 14 commands exercised). What remains: `describe` prints `contract_version` `"1.0"` and declares no `cannot_run` (item 5). `Status` stays `Planned`. **Why:** the contract's `MILE-6` is blocked on urzua vendoring `v1.3.0-rc.1`. | **structural** |
> | 2026-12-21 | Partly delivered: `urzua describe` now prints `contract_version` `"1.3"` and declares `cannot_run: report` for each exempt hook command (`harness hook`, the five `harness run` commands and `hooks run`; `mcp` is a server, not a hook, and declares none), a declaration of what the hooks already do under `ADR-114` item 1, tested in `agent_cli_contract_integration.rs`. What remains of item 5: `VERSION` names `v1.3.0-rc.1`, not the final `v1.3.0` tag, so it completes when `VERSION` and the vendored schemas match that tag. `Status` stays `Planned`. | **structural** |
