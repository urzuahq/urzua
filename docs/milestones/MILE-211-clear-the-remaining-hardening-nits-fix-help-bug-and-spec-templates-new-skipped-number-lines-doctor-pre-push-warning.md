---
Stable-Id: 01M6SSWJYRSZGQ0QWJYPMXXTF9
Status: Planned
Phase: '1'
Track: user-docs
Blocked-on: null
---
# 211 — Clear the remaining hardening nits: fix help, bug and spec templates, new skipped-number lines, doctor pre-push warning

## What

Clear four small leftovers of Phase 0 hardening: the stale `fix` help text, the `bug` and `spec` templates that show the wrong statuses and a stray toml block, the one stderr line per skipped number in `urzua new`, and the `doctor` warning for a missing pre-push hook where only a pre-commit hook is wired.

## Why

They are nits from the adopter end-to-end second pass (N8, M5 rest) and the first-pass cli and config reviews (`fix --help`, `templates/bug.md`, `templates/spec.md`), still open on main at `4c5de6f1` with no record. `new` prints 91 lines on a clone that holds 91 waivers and is killed by SIGPIPE when piped through `head`.

## Done means

- `fix --help` describes what `fix` applies today.
- `templates/bug.md` lists the statuses the `bug` type declares.
- `templates/spec.md` has no toml block.
- The harness lock is refreshed.
- `urzua new` prints one line naming the skipped range, not one per number; a test fails before the change.
- `doctor` warns only for a hook the repository's configuration says it wires, and a repository wiring only pre-commit gets no pre-push warning.
- A patch changeset names the CLI changes.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-07 | Initial record. **Why:** deferred during Phase 0 hardening and tracked by no record. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-12-10 | Partly delivered, still `Planned`: `fix --help` now describes what `fix` applies (test `fix_help_names_every_repair_and_mode_it_applies`). The bug and spec template edits and the harness lock need a protected path or no change: the template edits ship as a patch for a person to apply, and the lock already matches the bundle (`urzua harness status` reports every file ok). `urzua new` already prints nothing for a skipped number (ADR-93, Amendment of 2026-11-07; test `new_skips_a_number_claimed_on_another_branch_and_reports_it_in_json`), so the item's one-line outcome needs a maintainer decision. `doctor` cannot know which hook a repository wires: `hooks` has no way to say a hook is not wired, and `SPEC-3` says an absent key takes its default; that item needs a decision. **Why:** `MILE-211` is open to the items that remain. | **structural** |
