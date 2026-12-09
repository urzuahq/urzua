---
Stable-Id: 01M9EAZCK57ZK99R5GGEKCWKNK
Status: Fixed
Found-in: "The org roadmap page, reported by central on 2026-12-09"
Realized-by: test:rust/crates/urzua-cli/tests/roadmap_repo_integration.rs#the_html_page_shows_a_note_that_names_a_repository_next_to_that_repository@sha256:cada042bea1b6174344214805e07ed2d98a33008707338cbfdaa823449d97995
Implements: MILE-410
---
# 271 — The roadmap page lists a repository that has no roadmap with 0 open work and no reason beside it

## What was wrong

`urzua roadmap --repo <path> --format html` listed each repository as "(N records read, M open)" and
put every note in one flat list at the bottom of the page. A repository that declares no sequencing
pair read "0 open" with nothing beside it, so a reader could not tell "no open work" from "no roadmap
declared there": the note that said so (`no-sequencing-pair`, whose message starts with the repository
name) was only in the list at the bottom, apart from the line it explains. Reproduced with a second
repository whose `roadmap.pairs` is empty.

## Why nothing caught it

No test of the page read its notes, only its records and the repository counts, so nothing checked
that an explanation of an empty scope sits where the empty scope is shown (`SPEC-1`, no silent no-op).

## References

- `rust/crates/urzua-cli/src/commands/roadmap_page.rs`, the repositories list.
- `rust/crates/urzua-cli/tests/roadmap_repo_integration.rs`, the regression test.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, filed `Fixed` in the pull request that fixes it. **Why:** reported by central. | **structural** |
> | 2026-12-09 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/roadmap_repo_integration.rs#the_html_page_shows_a_note_that_names_a_repository_next_to_that_repository@sha256:cada042bea1b Reason: pin the regression test for the roadmap page repository notes **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-09 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
