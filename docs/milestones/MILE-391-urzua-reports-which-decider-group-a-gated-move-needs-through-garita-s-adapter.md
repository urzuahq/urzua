---
Stable-Id: 01M8STRZDR99R3YF6B96FJZE8B
Status: InProgress
Phase: '2'
Track: accountability-identity
Blocked-on: —
Implements: ADR-109
Depends-on: MILE-390, MILE-399
Priority: P0
Target: 2026-12-18
---
# 391 — urzua reports which decider group a gated move needs, through garita's adapter

## What

A gated status move produces a finding that names the decider group it needs (group id and the logins the base revision's `authority` table resolves for it), and garita's urzua adapter reads that finding from `urzua check` JSON.

## Why

Under the approved plan garita decides whether the right people approved; urzua only says who must. garita's RFC-13 judge query needs this finding in a stable shape.

The maintainer, in the org orchestrator's thread on 2026-12-01, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." The approved plan, as the org orchestrator summarised it: the harness calls garita, which returns one verdict from tool adapters, urzua first; CI, the commit hook and the harness all call garita; GitHub is the approvals ledger.

## Done means

- `urzua check --base`, and `urzua check --stdin-path` for a proposed edit, on a planted gated move each report the finding with rule, record, field, from and to status, gate, group id and logins, and the logins come from the base revision under `--base`, and from the commit given to `--stdin-path` (MILE-399), never from the proposed content. — evidence: test:rust/crates/urzua-cli/tests/decider_group_integration.rs#base_run_reads_the_logins_from_the_base_revision@sha256:9e12a775f90341df1f6d5834bfec1cb914dd99aa4c3e1b37dfa7a294204167e3, test:rust/crates/urzua-cli/tests/decider_group_integration.rs#stdin_at_reads_the_logins_from_the_named_commit@sha256:07f0c31a3ef6b8256be18d434ec1d55921c4ed83c6a430085ab277a25d241e58, test:rust/crates/urzua-cli/tests/decider_group_integration.rs#stdin_without_at_reads_the_logins_from_head_not_the_work_tree@sha256:1bd2d198cc648630936dcd1a839b3d8ecb6e140ae65618b80bf557b68a167f42
- The finding's JSON shape is documented in `docs/reference/` and covered by a test that fails if a field is dropped. — evidence: code:docs/reference/check.md@sha256:f3b3a88785e38ba87fbe584f50db86b1071a5792e941c9ae8f4718378cec3cdb, test:rust/crates/urzua-cli/tests/decider_group_integration.rs#base_run_reads_the_logins_from_the_base_revision@sha256:9e12a775f90341df1f6d5834bfec1cb914dd99aa4c3e1b37dfa7a294204167e3
- A CI step in this repository runs garita's judge on a planted gated move and its log shows the needs-group finding taken from urzua's report.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer approved the org plan (quoted above, relayed verbatim by the org orchestrator on 2026-12-01); filed at the orchestrator's request as planned work, not built. | **structural** |
> | 2026-12-07 | `Phase` 1 -> 2 (release plan cut list). **Why:** the maintainer adopted urzua's release plan and its cut list on the org status page on 2026-12-07, decision 1156: "a: Adopt the plan and the cut list"; blocked externally, and a cross-repo migration rather than the adopter's linter. | **structural** |
> | 2026-12-15 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: code:docs/reference/check.md@sha256:0d25f39a4cca Reason: the tests assert the whole status.decider-group-needed detail under --base, --stdin-path --at and --stdin-path at HEAD, and the reference documents its shape **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-15 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-cli/tests/decider_group_integration.rs#base_run_reads_the_logins_from_the_base_revision@sha256:9e12a775f903, test:rust/crates/urzua-cli/tests/decider_group_integration.rs#stdin_at_reads_the_logins_from_the_named_commit@sha256:07f0c31a3ef6, test:rust/crates/urzua-cli/tests/decider_group_integration.rs#stdin_without_at_reads_the_logins_from_head_not_the_work_tree@sha256:1bd2d198cc64 Reason: the tests assert the whole status.decider-group-needed detail under --base, --stdin-path --at and --stdin-path at HEAD, and the reference documents its shape **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-15 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 3 items resolved), lowest evidence tier Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-15 | Items 1 and 2 delivered: `status.decider-group-needed` (on by default at `info`) and its JSON shape in `docs/reference/check.md`, with tests pinned above. What remains is item 3, a CI step running garita's judge on a planted gated move: it edits `.github/workflows`, a protected path the maintainer applies. `Status` is the `InProgress` `urzua fix --apply` computed from 2 of 3 items, not `Done`. **Why:** `MILE-391`, `ADR-109`. | **structural** |
> | 2026-12-15 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/check.md` 0d25f39a4cca -> 4c8327f2b3fb. Reason: table.rs, check.rs and runner.rs gained status.decider-group-needed: its rule-table entry (default-on only where authority is declared), the committed config's record types carried to the rule, and the base_record_types context field; no other behaviour changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/check.md` 4c8327f2b3fb -> 80907fba4ed5. Reason: check.rs: the committed record-types loader is the shared load_base_record_types with a per-caller notice subject and consequence, and the discovery notices of load_context moved into a helper; behaviour unchanged. check.md: two added sentences on the committed config and on deleting authority **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/check.md` 80907fba4ed5 -> 4cf677cbeba0. Reason: check.md gains a paragraph on how the base's configuration is read and when the run refuses (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/check.md` 4cf677cbeba0 -> fe17a85c684f. Reason: check.md says a base with nothing at the --config path is judged by its default configuration beside the head's (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/check.md` fe17a85c684f -> 635a04cbb15e. Reason: check.md says exactly when a base that cannot be read refuses the run and the one exception (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/check.md` 635a04cbb15e -> 6c8d5c6c6d75. Reason: check.md says when the notices about the base's configuration appear and to give --config an absolute path (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/check.md` 6c8d5c6c6d75 -> cb22b2f19678. Reason: check.md gained text on the base's name, the working directory and committed content; the part on status.decider-group-needed is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/check.md` cb22b2f19678 -> f3b3a88785e3. Reason: check.md: the item on committed content says what a run with an actors file refuses; the part on status.decider-group-needed is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
