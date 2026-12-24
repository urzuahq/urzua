---
Version: '0.15'
Date: 2026-09-19
Status: Accepted
Embodiment: Verified
Realized-by: code:Makefile@sha256:756c5a3f0ace9039582f36ccb0cdb90fcf88039db553605810fba28a314754a7
Author: beauwilliams
Stable-Id: 01M2VNAMK7V28A67T84JZ5NZPP
Subject: 'What each top-level directory holds, and the rules the root obeys -- the living counterpart to ADR-4''s decision to organize by language.'
Implements: ADR-4
Parent: SPEC-1
---
# SPEC-21 — Repository layout

## Purpose

`ADR-4` decided to organize this repository **by language at the root**, and carried a table of
reserved top-level names to make the decision concrete. An ADR is a frozen, point-in-time decision
fact (`SPEC-18`); a directory listing is current truth that changes as the repository does. Those are
different kinds of statement, and the table has already drifted from both directions:

- **`corpora/` is reserved and does not exist.**
- **`scripts/` exists and is not reserved** -- it holds `generate-dashboard.py`, which `ADR-37` cites.

Neither is a defect in `ADR-4`. The decision it records is unchanged and correct; what aged is the
inventory attached to it, which is what this spec now holds.

## Layout

| Path | Contents |
|---|---|
| `rust/` | Cargo workspace: the `urzua` CLI and its crates (`urzua-cli`, `urzua-core`, `urzua-io`, `urzua-id`, `urzua-agdr`, `urzua-mcp`). |
| `docs/` | Governance records -- ADRs, RFCs, specs, bugs, milestones, waivers. Language-agnostic by nature; the record format is the contract every language directory implements against. |
| `scripts/` | Repository tooling belonging to no language directory. Currently `generate-dashboard.py` (`ADR-37`), `generate-rule-table.py`, the install script `install.sh` with its tests `install-test.sh`, and the Homebrew formula renderer `homebrew-formula.sh` with its tests `homebrew-formula-test.sh` (`MILE-217`). |
| `ts/` | TypeScript/Node: agent-harness integrations, editor plugins, dashboard. **Reserved; holds a README only.** |
| `platform/` | Deployment targets and infrastructure, per environment. **Reserved; holds a README only.** |
| `.urzua/` | This repository's own `config.yaml` and record templates -- the tool's configuration of itself. |
| `.github/` | Workflows, `actions/` (composite actions, among them the `urzua-gate` gate), `ISSUE_TEMPLATE/`, `PULL_REQUEST_TEMPLATE.md`, `release-paths` (`ADR-49`), and `scripts/` (the CI and release guard scripts, `BUG-48`). |
| `.claude/` | Claude Code settings (whose hooks call `urzua harness hook`) and the slash commands under `commands/` for drafting and maintaining records. |
| `.claude-plugin/` | `marketplace.json`, the Claude Code marketplace entry that lists the plugin under `plugins/claude-code`. |
| `plugins/` | Agent plugins; `claude-code/` registers the same hooks and slash commands as `urzua harness install`, calling the installed binary. |
| `.changeset/` | Pending release fragments (`ADR-29`), consumed by `knope` at release time. |
| `.git-hooks/` | The pre-commit and pre-push hooks installed by `make hooks-install`. |
| `.garita/` | `config.yaml`, the risk classes `garita risk` reads to say whether a change needs a person to merge. |
| `.podio/` | `config.yml`, the orchestration settings podio reads for this repository: which of the status page's Merge, Accept and Apply buttons work, and the review gates it runs on a pull request (`gates`); they are read from the default branch. |

Root files: `Makefile`, `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`,
`SECURITY.md`, `LICENSE`, `CHANGELOG.md`, `knope.toml`, `.coderabbit.yaml`, `.gitignore`.

`corpora/` is **not** currently reserved. `ADR-4` named it for `SPEC-4`'s fixtures, which are unbuilt
(`MILE-101`); the directory is claimed when that milestone builds them, and naming it before then is
the speculative reservation this spec exists to stop accumulating.

## Rules

1. **Nothing language-specific at the root.** No `Cargo.toml`, no `package.json`, no `pyproject.toml`.
   The root holds the files listed above, the dot-directories, and the language directories.
2. **Every language directory is entered through the root `Makefile`.** Contributors go through the
   root dispatch rather than each ecosystem's native commands, which is `ADR-4`'s accepted cost.
3. **A directory is listed here when it exists**, not when it is anticipated. A reserved-but-empty
   directory is marked as such, so the difference between *planned* and *present* is readable.

## Success criteria

1. This table matches `ls -A` at the repository root -- `-A`, because half the entries it
   lists are dot-directories that plain `ls` hides, which is how the first version of this table
   shipped omitting three of them. A directory present and unlisted, or listed and
   absent, is a finding against this spec. A test enforces it: `layout_table_integration.rs`
   compares the top-level entries of the table and of the root-files line with the entries git sees at the
   repository root (tracked or untracked, gitignored entries excepted) and fails on any entry in one
   and not the other.
2. `ADR-4` is not edited to track layout changes. It records why the layout is language-first; this
   spec records what the layout is.

## References

- ADR-4 -- the decision, and the table this supersedes in function.
- ADR-37 -- `scripts/generate-dashboard.py`.
- ADR-49 -- `.github/release-paths`.
- SPEC-1 -- restated this layout until 2026-09-19, when it was narrowed to the CLI.
- MILE-101 -- builds `SPEC-4`'s fixtures, and claims a `corpora` directory, which does not exist yet, when it does.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-19 | Filed at `Version: 0.1`. **Why:** `ADR-4` carried a reserved-names table that had drifted in both directions -- `corpora/` reserved and absent, `scripts/` present and unlisted -- because a frozen decision cannot track a living inventory. Split out when `SPEC-1` was narrowed to the CLI and its restatement of the layout needed a home that was not a second copy. | **substantive** |
> | 2026-09-19 | Table corrected against `ls` on the day it landed. **Why:** it failed its own success criterion 1 immediately -- `.urzua/`, `.changeset/` and `.git-hooks/` existed and were unlisted, `ts/` was called empty while holding a README, and rule 1 named a `CLAUDE.md` that is not in this repository. Caught by review, which is the second time a record has been filed asserting something the working tree contradicts; the criterion is now checkable rather than aspirational. | **substantive** |
> | 2026-09-19 | Success criterion 1 names `ls -A`, not `ls`. **Why:** plain `ls` hides `.urzua/`, `.changeset/`, `.github/` and `.git-hooks/` -- four of the nine entries this table lists -- so the criterion could not have detected the omission it was written to prevent, and did not. | **substantive** |
> | 2026-11-04 | `Embodiment` recomputed by `urzua fix`: `Drift detected`. **Why:** every file named in `Realized-by` has changed since this line was last verified, and this pass did not re-verify it, so the record states the drift instead of a stale `Verified`; the Decision is unchanged. | **substantive** |
> | 2026-11-04 | Tool-authored (by beauwilliams): recomputed `Embodiment` from `Realized-by: code:Makefile, test:.github/workflows/checks.yml` -- stated `Verified` disagreed with the computed value. | **structural** |
> | 2026-11-04 | Bumped to `0.2`. The reference to the not-yet-created corpora directory now says it does not exist yet, instead of naming a path that `citation.path-exists` correctly reports as missing. **Why:** `MILE-143` -- the rule is now enabled in this repository. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: Makefile@sha256:fb9fda4c8508, .github/workflows/checks.yml@sha256:4afa5fe0db59 Reason: Pinned the files as they are now after checking each against the record it evidences: config.yaml and the own-config test still declare the adr, rfc, spec and condition types that SPEC-16, SPEC-17, SPEC-18 and SPEC-23 describe, with spec_shipped_integration.rs, rules/roadmap.rs, condition_type_integration.rs and work_types_integration.rs behind them, check.rs, rules.rs, check_integration.rs and fail_on_integration.rs still implement urzua check (SPEC-2), the workflows, the install-knope action and the release and gate test scripts still make up the pipeline SPEC-20 describes, the Makefile and checks.yml still dispatch the repository layout of SPEC-21, the harness modules, the bundled hook script and the harness integration tests still implement the request, verdict and adapter layout of SPEC-24, config.rs and the own-config and field-levels tests still implement SPEC-3, and acceptance.rs and acceptance_property.rs still implement SPEC-4. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Embodiment` from `Realized-by: code:Makefile@sha256:fb9fda4c85083447873cd372df238eae66f507575c2257c8f275f2253e4ae436, test:.github/workflows/checks.yml@sha256:4afa5fe0db59c78f2954f105354af9f42c4fef044c7a0e960384c59aa880313d` -- stated `Drift detected` disagreed with the computed value `Verified`. | **structural** |
> | 2026-11-08 | Bumped to `0.3`. The `code:` and `test:` locators of `Realized-by` are now hash-pinned by `urzua reverify --pin-only` (the `Pinned` row above) and, where the record stated `Drift detected`, its `Embodiment` was recomputed (the tool-authored row above); no behaviour this spec describes changes. **Why:** `MILE-129`, `ADR-97` section 10: a claim is renewed only over pinned code and test evidence, so the corpus is pinned once before expiry is enabled. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` fb9fda4c8508 -> ccc04e61c2e3, `.github/workflows/checks.yml` 4afa5fe0db59 -> 3bd0a6795184. Reason: Read the diff of each pinned file since the pin taken earlier in this branch (the changes main landed in ADR-98's sharded CI and the milestone Kind amendment) and the claim still holds. Makefile: the rust-test target now runs the tests through .github/scripts/ci-tests.sh (nextest, doctests and the acceptance runner under the leak guard) and the Makefile gained the ci-gate-test and nextest-pin targets, and the targets the record relies on are unchanged; checks.yml: the single rust job became parallel lint, build, three nextest test shards, four acceptance shards, an acceptance-gate and a result job (ADR-98), and every step the record relies on (fmt, clippy, deny, the records gate, the release guards, the rule table check, the gate action tests and harness status) is still run. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 3bd0a6795184 -> a201f4e57f5f. Reason: checks.yml: the only change since the pinned version is the four tool-download curl lines (cargo-deny, cargo-machete), which gained --retry 5 --retry-all-errors --retry-delay 5 and changed -sSLfo to -sSLf with a separate -o (#441); no step, job or check changed, so the evidence still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.5`. Re-pin rows in this revision log were reworded to name who re-verified, matching the tool's wording since 2026-11-09; hashes, reasons and dates are unchanged. **Why:** Maintainer decision, 2026-11-09. | **structural** |
> | 2026-11-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` a201f4e57f5f -> ad6ab57882df. Reason: checks.yml gained one additive, report-only step in the build job (no stale evidence pins: runs fix --rebaseline without --apply and fails unless the report status is ok); no existing step changed, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-10 | Bumped to `0.6`. The re-baseline row above records a structural change, which requires a version bump; the Decision and the pinned claim are unchanged. **Why:** the new stale-pin guard step changed the pinned `checks.yml`, so this record was re-pinned in the same pull request. | **structural** |
> | 2026-11-13 | Bumped to `0.7`. Layout table amended to match the tree: added `.claude/`; the `scripts/` row names `generate-rule-table.py`; the `.github/` row lists `actions/`, `ISSUE_TEMPLATE/`, `PULL_REQUEST_TEMPLATE.md` and `scripts/`. Success criterion 1 is now enforced by `layout_table_integration.rs`, and its `Verifies: SPEC-21` back-pointer replaces the workflow file in `Realized-by`; the test compares against the entries git sees (tracked or untracked, gitignored excepted), so a developer's ignored `.DS_Store` or `.idea/` does not fail it. **Why:** a re-read found the table behind the repository again; the criterion existed but nothing ran it. | **substantive** |
> | 2026-11-16 | Bumped to `0.8`. The `scripts/` row names `install.sh` and `install-test.sh`, the release install script and its tests. **Why:** `MILE-217` adds a one-line installer that is fetched by release tag from `scripts/install.sh`, so the layout table has to say it lives there. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` ccc04e61c2e3 -> 8ac4c5bd1ebd. Reason: Read the diff of the Makefile: it only adds the install-script-test target (runs scripts/install-test.sh), lists it in .PHONY and in the ci target's prerequisites; the targets that dispatch the layout this record describes are unchanged, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-17 | Bumped to `0.9`. Layout table: added `plugins/` and `.claude-plugin/`; the `.claude/` row no longer names hook scripts, since its hooks call the binary. **Why:** `MILE-339` moves the harness into the binary and `MILE-280` adds the Claude Code plugin and its marketplace entry at the root. | **substantive** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 8ac4c5bd1ebd -> 90e1f9eef6be. Reason: Read the diff of Makefile against main. Makefile: adds the conform target with its CONFORM_BIN and CONFORM_SCHEMAS variables and lists it in .PHONY; no existing target changed. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 8ac4c5bd1ebd -> 5794e8d253d7. Reason: Read the diff of the Makefile: only the help text of the hooks-install target changed, to say the pre-commit hook checks against MERGE_HEAD during a merge; no recipe or other target changed, so the claim about the Makefile still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 5794e8d253d7 -> 2ec6154f8a65. Reason: Makefile: adds the conform target (CONFORM_BIN, CONFORM_SCHEMAS, and a recipe that runs the contract kit's conform.py with --require-run against the built binary) and names it in .PHONY; no other target changes **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-28 | Bumped to `0.10`. The layout table lists `.garita/`, the risk classes `garita risk` reads. **Why:** pull request 662 adds `.garita/config.yaml` (the maintainer's decision #43 on the org status page, 2026-11-28: every urzuahq repository declares its own garita risk classes). | **structural** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 2ec6154f8a65 -> 3dfcdd16fc11. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-02 | Bumped to `0.11`. The layout table lists `.orch/`, the orchestration page's settings. **Why:** pull request 706 adds `.orch/config.yml`, at the org orchestrator's request of 2026-12-02 relaying the maintainer's decision that the page's Merge and Accept buttons work only for repositories that turn them on there. | **structural** |
> | 2026-12-02 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 3dfcdd16fc11 -> 8f97f1082b39. Reason: Makefile adds the bench-stdin-path target, which runs scripts/bench-stdin-path.py (MILE-398), and lists it in make ci; no other target changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Bumped to `0.12`. The `.orch/` row names the Apply button and the review gates (`gates`) as well as Merge and Accept. **Why:** pull request 756 adds `gates.coderabbit` to `.orch/config.yml` (the maintainer's Apply, task 1642 on the org status page, at the org orchestrator's request relaying kit decision 0006), and the row had not named `page.apply`. | **structural** |
> | 2026-12-14 | Bumped to `0.13`. The `scripts/` row names `homebrew-formula.sh` and `homebrew-formula-test.sh`. **Why:** `MILE-217`'s Homebrew formula is rendered by a script in `scripts/`, so the layout table has to say it lives there. | **substantive** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 8f97f1082b39 -> 7b3ad660ab0c. Reason: Makefile adds the homebrew-formula-test target, which runs scripts/homebrew-formula-test.sh, and lists it in .PHONY and in make ci; no other target changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Bumped to `0.14`. The layout table lists `.podio/`, podio's settings, a copy of `.orch/config.yml`. **Why:** pull request 863 adds `.podio/config.yml` at the org orchestrator's request for podio's cutover; `.orch/config.yml` stays as the rollback path. | **structural** |
> | 2026-12-15 | Bumped to `0.15`. The layout table drops `.orch/` and the `.podio/` row names what the file holds, the settings podio reads. **Why:** podio confirmed it reads `.podio/config.yml` for this repository (podio 3994, relayed by the org orchestrator on 2026-12-15), so `.orch/config.yml`, kept as the rollback path, is removed. | **structural** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 8f97f1082b39 -> 7998f2ca5e99. Reason: added the test-changed and test-changed-script-test targets, put the latter in make ci, and extended the hooks-install help text; no existing target changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 7998f2ca5e99 -> ed5b5ab0b623. Reason: Makefile: the test-changed target passes TEST_CHANGED_ARGS to the script and its help text names it; the ci target's prerequisites gained test-changed-script-test; no existing target's recipe changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` ed5b5ab0b623 -> 09b29e5ba3d7. Reason: Makefile: only the hooks-install help text changed since the last pin (pre-push runs test-changed once the hook change is applied). Correction to the previous row's reason: the change before it was only the test-changed recipe, which now passes TEST_CHANGED_ARGS, and its help text; the ci prerequisite change belongs to the earlier row **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `Makefile` (Realized-by) 09b29e5ba3d7 and 7b3ad660ab0c -> 21e92ed95360; the new hash is the merged file's, which is the pinned file as merged by hand in the working tree, because git could not merge the two re-pinned commits of it automatically. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-22 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 21e92ed95360 -> 46b5ade583b8. Reason: checks.yml's contract conformance step no longer passes allow-prerelease, and the Makefile's conform target fetches the vendored commit itself and joins make ci, which docs/reference/ci.md now says; VERSION names v1.3.0 on the same commit as before; one contract test also checks next_action_argv **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 46b5ade583b8 -> 756c5a3f0ace. Reason: Makefile: only the default of BASE for records-base changed, from the short name of the remote main branch to its full ref; the target this record relies on is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
