---
Status: InProgress
Stable-Id: 01M1YR7GH547SCN3Z4Q9Z9WCVH
Phase: '1'
Track: user-docs
Blocked-on: —
Priority: P2
Target: 2027-01-08
---
# 70 — Ship public-facing user documentation as the project is built

## What

Public-facing user documentation beyond README/CONTRIBUTING/CHANGELOG: a command reference, the
config schema (record types, header shapes, required fields), the adoption walkthrough, and the
record-type model, written incrementally as each feature ships rather than backfilled once the
backlog is "done." No format/hosting decided yet -- could be a `docs/` directory of plain markdown
GitHub already renders, or a generated site; that choice is separate from committing to write the
content as it ships.

## Why

Documentation written after the fact is a reconstruction, not a record of the reasoning that was
fresh at the time -- the same argument ADR-29 already made for changesets over a hand-written
changelog, extended to user-facing docs generally. This project already has running proof of the
opposite failure: `CHANGELOG.md` currently misdescribes what commands are real because writing it
was deferred past the point anyone had the context fresh (MILE-40). Positioned right after Phase 0
bootstrap specifically so it doesn't repeat that failure at a larger scale once more of the roadmap
ships.

## Done means

- The public documentation set exists beyond the README, contributing guide and changelog: a command reference for every shipped command. — evidence: spec:docs/reference/commands.md
- The public documentation set includes the config schema (record types, header shapes, required fields). — evidence: spec:docs/reference/config.md
- The public documentation set includes the adoption walkthrough and the record-type model. — evidence: spec:docs/reference/adopt.md, spec:docs/reference/record-model.md
- A feature's documentation lands in the change that ships it, and a command with no reference page is reported by a check or listed here. — evidence: test:rust/crates/urzua-cli/tests/command_reference_integration.rs@sha256:b13ddefd3af2e52f80276020b568b7a9771aafc22acbd3d71e4ae062ab052c28
- The format and hosting are decided in an ADR first.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2027-01-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/command_reference_integration.rs@sha256:b13ddefd3af2 Reason: the test reads the command list from the binary's own help and fails when a command has no section with a usage line in the command reference **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |

> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. Derived from this record's What and Why; `Status` unchanged. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-11-13 | InProgress: the user documentation exists under `docs/reference/` (start at its README, linked from the project README) and covers install, `init` and adoption, the config file, `check`, `check --base` and its JSON output, every shipped command, CI (the gate action and the stale-pin step), the agent harness, waivers and drift. Evidence is attached to the three items it satisfies. Two items stay open: no check reports a shipped command that has no reference page, and the format and hosting decision has no ADR yet, which needs the maintainer's decision. Pages chosen as plain markdown under `docs/reference/` follow the existing directory; that is not a hosting decision. **Why:** the milestone is partly delivered, so it is not `Done`. | **substantive** |
> | 2026-12-24 | `Target` set to 2027-01-08, release R3; `Status` unchanged. Left: a check for a command with no reference page, and the ADR on format and hosting. **Why:** the maintainer agreed to "Mark R2 as shipped on your site, with the leftovers moved to 8 January" with "Yes to all" (decision 5171, 2026-12-24, in chat). | **structural** |
> | 2027-01-01 | The item on a command with no reference page carries evidence; `Status` unchanged. A test reads the commands from the binary's own `--help` and fails when one has no section with a usage line in `docs/reference/commands.md`. It found `harness run question` and `harness run answer` missing, and both are there. Left: the ADR on format and hosting. **Why:** a shipped command could go undocumented with nothing to say so. | **structural** |
