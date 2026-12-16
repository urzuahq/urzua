---
Stable-Id: 01M9ZVC3NASYS38K7NWMYYS3DF
Status: Fixed
Found-in: main at 0548ba3 (CI run 49824205186), after pull request 876 turned on the milestone priority rules
Realized-by: test:rust/crates/urzua-cli/tests/drafting_commands_integration.rs#each_command_drafts_a_record_that_check_examined_and_passes@sha256:12119f404f4c743dd1e5796c262502e5033e123ab83ee445e48e441185bf87d7
Implements:
---
# 294 — Main is red: milestones drafted from the template fail the priority rules, which require a Priority the template never asks for

## What was wrong

Pull request 876 made `Priority` required on a `Planned` or `InProgress` milestone, but this
repository's milestone template had no `Priority` line. A milestone drafted with `/milestone` or
`urzua new milestone` therefore had no `Priority` field to fill, and `check` reported it. Three
tests in `drafting_commands_integration.rs` that draft a milestone and finish it failed on `main`:
`each_command_drafts_a_record_that_check_examined_and_passes`,
`finishing_twice_with_nothing_changed_succeeds_both_times` and
`a_scaffolded_value_changed_between_two_finishes_is_refused_like_the_first_time`.

The fix adds a `Priority` hint line to `.urzua/templates/milestone.md`, so a drafted milestone
lists `Priority` in `to_fill`, and the tests' fill helper sets it as an author would.

## Why nothing caught it

Pull request 876 changed the configuration and fixed the fixtures it saw fail. It did not touch
the template the drafting tests read, and it merged without a green run of those tests on its
final head, so the failure first showed on `main`.

## References

- Pull request 876, the priority rules.
- Pull request 880, which makes `urzua new` draft the first listed option and so writes a default
  `Priority`; it replaces this hint line (see the 2026-12-16 revision row).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-16 | Initial record, filed `Fixed` with its fix. **Why:** main was red on 0548ba3. | **structural** |
> | 2026-12-16 | Pull request 880 replaced the template's `Priority` hint line with `Priority: P2 \| P0 \| P1 \| P3`, which `urzua new` drafts as `P2`; the tests' fill helper no longer sets `Priority`. **Why:** the hint line was only a stopgap until `urzua new` took the first listed option. | **structural** |
