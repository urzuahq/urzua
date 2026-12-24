---
Stable-Id: 01M85PWD56FXDNSZBVFQ9K0J5Z
Status: Done
Phase: '1'
Track: integrations
Depends-on: COND-0007, MILE-359, MILE-365, MILE-366, MILE-367, ADR-114
Blocked-on: —
Priority: P3
---
# 369 — The contract's conformance runner passes against the urzua binary in CI

## What

This repository's CI runs the contract's conformance runner (`scripts/conform.py`, Python) against the built `urzua` binary, at the release candidate the contract tags with the runner (`COND-0007`) and that this milestone vendors (`VERSION`, schemas, `SHA256SUMS`), in a directory where `describe` and every command it marks `safe` run, and the job is part of the required gate.

## Why

Contract 1.1 (the published agent CLI contract's RFC-4) is taken whole: urzua prints `contract_version` `"1.1"` only when every piece below is delivered (`MILE-370`). Passing the runner in CI is a condition of 1.1 (RFC-4 section 9). The runner is in no contract tag yet (`COND-0007`), and the contract's section 10 has its 1.1 tag wait for both tools to pass it against a release candidate, so this milestone vendors and runs against that candidate and `MILE-370` vendors the final tag. The runner checks `describe`, empty stderr, exit codes against `status`, the argument forms and `--version`. It does not run hooks (section 5.1 is tested by each tool, here in `MILE-368`). The edit to `.github/workflows` is the maintainer's, because it is a protected path; the runner's pinned source, its invocation and the job it adds are written in the PR that ships it.

## Done means

- A workflow job runs the runner against `rust/target/release/urzua` at the vendored release candidate and fails the `ci` gate when the runner fails (the maintainer's edit; the exact job is in the PR). — evidence: code:.github/workflows/checks.yml@sha256:3bae80e7eea0adc3b35dfc28bf529c5b77c8da6957e1a2b7639142c83f789b6c
- The runner passes locally against a release build, and a planted violation (a command that writes to stderr, found in `MILE-366`'s test) makes it fail, shown in the PR description. — evidence: code:Makefile@sha256:46b5ade583b80c1eb20eb0d494223ef72cb8ea6aafb0b67a1d2d29b6fb0a8dc2, test:rust/crates/urzua-cli/tests/agent_cli_contract_integration.rs#every_command_that_prints_a_report_writes_nothing_to_stderr@sha256:c34a90509e4e815c9dea4bf72a6c7e1c8201ccb2b9ad471c83537645f261909e
- `SPEC-20` and `docs/reference/ci.md` name the job, each spec with a revision row, and `make ci` runs the same command so a contributor can run it. — evidence: code:Makefile@sha256:46b5ade583b80c1eb20eb0d494223ef72cb8ea6aafb0b67a1d2d29b6fb0a8dc2, code:docs/reference/ci.md@sha256:c213b6dd759ea170dc275ced5ba29cdbe8ee60cdff6ea3d2c080b06bded7df9e

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-24 | Filed as planned work: nothing built, no evidence yet. It is one piece of conforming to the published agent CLI contract 1.1, whose RFC-4 the maintainer accepted: "I accept RFC, and yes allow option can be outside rule" (the contract's RFC-4, revision row of 2026-11-24). | **substantive** |
> | 2026-11-24 | Part delivered, `Status` stays `Planned`: the `sequence.status-agreement` rule keeps a milestone blocked by unfinished predecessors from claiming progress, and `Depends-on` names five that are not `Done`. The release candidate `v1.1.0-rc.3` (commit `51ca7dc325f60e041f9925c59683101b87de5caf`) was vendored on this branch under `rust/crates/urzua-cli/tests/fixtures/agent-cli-contract/` (`VERSION`, seven schemas, `SHA256SUMS`, byte-compared against the tag); main has since vendored `v1.1.0-rc.4` (#647), and the merge keeps main's files. `make conform` runs the runner against a built binary (`CONFORM_KIT` names a checkout of the contract). Run against the merged branch at `v1.1.0-rc.4`, the runner returns `warn`, not blocking: 14 commands, 12 exercised, with `migrate schema` and `import` answering `not-run` (`usage`). What remains: the workflow job and the required-gate entry (the maintainer's edit to `.github/workflows`), `SPEC-20` and `docs/reference/ci.md`, and the runner passing in CI. **Why:** `COND-0007` is met by that tag, which unblocks vendoring and running it. | **structural** |
> | 2026-12-09 | Waits on `ADR-114` (`Proposed`), added to `Depends-on`. If it is accepted, this milestone targets agent CLI contract 1.3, the version whose RFC-9 (Draft) lets urzua declare `cannot_run: report` for its exempt hook commands, in place of 1.1, and any item that assumes a hook blocks without the binary is waived citing `ADR-114`. Items are unchanged until then. `Status` stays `Planned`. **Why:** central's relay of 2026-12-09: "edit ADR-114 to cite it, re-scope MILE-369/370". | **structural** |
> | 2026-12-22 | Delivered at contract 1.3. The step is in `checks.yml`'s `build` job (pull request 900, the maintainer's commit), part of the required `ci` check; `make ci` runs `make conform`; `SPEC-20` and `docs/reference/ci.md` name it. The planted violation, a wrapper that writes to stderr, makes the runner exit 2 (this row's pull request). `Depends-on` drops `MILE-368`: the runner does not run hooks, and what is left there is how hooks print. **Why:** contract 1.3 is final, relayed by the org orchestrator on 2026-12-22 (4677). | **structural** |
> | 2026-12-22 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 4 locators pinned, 3 file-level, 1 scoped. Evidence: code:.github/workflows/checks.yml@sha256:3bae80e7eea0, code:Makefile@sha256:46b5ade583b8, test:rust/crates/urzua-cli/tests/agent_cli_contract_integration.rs#every_command_that_prints_a_report_writes_nothing_to_stderr@sha256:c34a90509e4e, code:docs/reference/ci.md@sha256:afabeda383ce Reason: read each: the contract tests validate check, not-run, placeholder and describe reports, VERSION names v1.3.0, and checks.yml, the Makefile and ci.md carry the conformance step **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-22 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 3 items resolved), lowest evidence tier Implemented` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-22 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/ci.md` afabeda383ce -> faf13d7af882. Reason: docs/reference/ci.md says that make conform fetches its runner over the network and how to run it offline; nothing else in the file changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/ci.md` faf13d7af882 -> c213b6dd759e. Reason: ci.md gains a paragraph on reading who may decide from the base branch; the action's inputs are as described before (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
