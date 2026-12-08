---
Stable-Id: 01M993208N2YWMAC6B8MEYQG4S
Status: Fixed
Found-in: 'filing MILE-406, 2026-12-07: `urzua check --base` reported header.scaffold-mismatch on it'
Realized-by: test:rust/crates/urzua-cli/tests/scaffold_implements_integration.rs#a_milestone_and_a_bug_that_set_implements_match_the_scaffold@sha256:40c9b9284a494e2c869cf185e6558f89dd48444e750ceb575a2eb7571b6ef15e
Implements: MILE-103
---
# 260 — The milestone scaffold has no Implements line, so a milestone that sets it as AGENTS.md asks reads as a scaffold mismatch

## What was wrong

`AGENTS.md` ("Use the tool on itself") tells an agent to track planned work with `urzua new milestone` and to "set `Phase`, `Track`, and `Implements` ... honestly". `urzua new milestone` writes `Stable-Id`, `Status`, `Phase`, `Track` and `Blocked-on`, and no `Implements`, because `.urzua/templates/milestone.md` has no `Implements` line. A milestone that follows the instruction therefore differs from the scaffold, and `header.scaffold-mismatch` reports it ("'Implements' is not a field urzua new writes"). MILE-406 carries the finding. The bug scaffold has the same gap: `AGENTS.md` asks a bug to cross-link the milestone that plans its fix "via a real `Implements` pointer", and `urzua new bug` writes none, so this record carries the finding too.

The rule is `info` here and measures `MILE-103` item 3. Records that follow this repository's own instructions inflate that measure, so it no longer tells hand-authoring apart from correct use.

## Why nothing caught it

The template was checked for producing a valid record (`#445`), not against the fields `AGENTS.md` asks an author to set. Nothing compares the two.

## References

- `MILE-103` (item 3, the scaffold-mismatch measure), `.urzua/templates/milestone.md` (a protected path: the fix is a maintainer edit or a page Apply), `AGENTS.md` "Use the tool on itself".
- The fix: `.urzua/templates/milestone.md` gains an `Implements` line after `Track`, and `.urzua/templates/bug.md` one after `Realized-by`, the order this corpus already writes them in. `urzua new` writes each blank, and a blank `Implements` is no finding. The regression test runs `urzua new milestone` and `urzua new bug` under this repository's own config and templates, sets `Implements`, and asserts `check --base` reports no `header.scaffold-mismatch`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Open`. **Why:** found while filing MILE-406; the template is a protected path, so the fix goes to the maintainer as a patch. | **structural** |
> | 2026-12-07 | References name the fix and the regression test. **Why:** the template lines reach the pull request that fixes this as a maintainer-applied patch, since the templates are protected; the test fails until they are applied. | **structural** |
> | 2026-12-07 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/scaffold_implements_integration.rs#a_milestone_and_a_bug_that_set_implements_match_the_scaffold@sha256:40c9b9284a49 Reason: the BUG-260 regression test, written in this change, runs urzua new milestone and bug under this repository's own templates and asserts no header.scaffold-mismatch once Implements is set **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-07 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
