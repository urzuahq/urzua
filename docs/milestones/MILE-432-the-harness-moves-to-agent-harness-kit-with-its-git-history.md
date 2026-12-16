---
Stable-Id: 01M9X7EB1ZAPP3V82RJHKF24W7
Status: Planned
Phase: '2'
Track: harness
Blocked-on: —
Implements: ADR-109
Depends-on: MILE-392
Priority: P2
---
# 432 — The harness moves to agent-harness-kit with its git history

## What

The harness code leaves urzua for `urzuahq/agent-harness-kit` with its git history: `git filter-repo` on a fresh clone keeps the harness paths, their tests, the bundle, the plugins, `scripts/hooks` and `agent-harness.md`, renamed into `crates/agent-harness-kit/`.

## Why

Moving the files without their history loses the reasons behind each guard. The kit is a separate binary that runs `urzua` and depends on no `urzua-*` crate (`ADR-109`, `MILE-392`: "only through their JSON command lines"; urzua's crates are `publish = false`). Records stay in urzua; the kit starts its own spec from `SPEC-24`. The repository `urzuahq/agent-harness-kit` exists, public and empty.

The maintainer, decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."

## Done means

- The kit repository's history carries the harness paths from this repository with their commits, shown by `git log --follow` on a moved file reaching a pre-move commit.
- Every `(#N)` in a moved commit message reads `(urzuahq/urzua#N)`, shown by a grep of the kit's history finding no bare `(#N)`.
- The commit map from old to new shas is published in the kit.
- The kit builds with no `urzua-*` crate dependency, enforced by a `cargo-deny` ban that fails when one is added.
- A lint test forbids `urzua_core` and discovery imports on the kit side, shown failing on a planted import.
- Before judging, the kit checks `urzua describe` for the `judge` command, and refuses with a clear message when it is absent, shown by a test.
- The kit's CI runs against a pinned urzua release, and nightly against urzua's `main`.
- The kit's own `SPEC-1` is filed from `SPEC-24`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial record, `Status: Planned`. **Why:** filed from the harness extraction plan of 2026-12-15 (phase 0b), approved in decision 3885 (quoted above); the maintainer pushes the first history and the kit's release workflow; planned work, not built. | **structural** |
> | 2026-12-15 | `Implements` corrected to `ADR-109`; `Status` unchanged. **Why:** the independent review of the phase 0b pull request found `Implements: MILE-395` wrong, since `SPEC-6` has `Implements` name the decision a milestone realizes; the ordering is in `Depends-on`, and milestones declare no `Parent` field. | **structural** |
