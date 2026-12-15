---
Stable-Id: 01M2178DSHWKHW4BCSW03MPGV3
Status: Planned
Phase: '1'
Track: schema-governance
Blocked-on: —
Priority: P3
---
# 88 — Check ADR Amendment sections are dated and preserve the original Decision text

## What

A new `check` rule verifying, for every `Accepted` ADR with one or more `## Amendment (...)`
sections: (1) each is dated in a consistent, parseable format, and (2) the original `## Decision`
section's text is never altered by the same commit that adds an Amendment — the two mechanical
guarantees this project's entire "never silently rewrite an Accepted decision" discipline actually
depends on.

## Why

Found live: `## Amendment (DATE): ...` is used 6 times across 5 `Accepted` ADRs this session alone
(`ADR-14`, `ADR-33`, `ADR-34`, `ADR-36`, `ADR-38`) and is arguably the single most safety-critical
convention in this project, yet **zero rules check anything about it** — no rule verifies dating,
none verifies the original Decision text survives. Validated by audit: every existing instance is
correctly dated and correctly scoped to an `Accepted` record (no violations found), and a spot-check
of `ADR-38`'s actual amendment commit confirmed the Decision text really was left untouched, not
just claimed to be. So the discipline has held so far -- entirely on trust, unlike `revision-log.
change-class-required`, which already gives specs' equivalent convention (a Why-bearing, classified
revision-log entry) real mechanical backing.

## Done means

- An ADR-amendment rule reports an Accepted ADR whose `## Amendment (...)` section is not dated in a consistent parseable format.
- A guard reads git history to report a commit that adds an Amendment while altering the original `## Decision` text.
- A fixture covers an undated amendment and an altered Decision, and a compliant ADR passes.
- The rule is declared in urzua's own `.urzua/config.yaml` and urzua's own ADRs pass it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-08 | Initial milestone. **Why:** found live and validated while auditing which prose conventions across the corpus are load-bearing enough to deserve mechanical enforcement, following the same investigation that led to rejecting RFC-21. | **structural** |
> | 2026-09-17 | Reshaped by `ADR-53`. **Why:** filed as "a new `check` rule". It is a configured rule now. The engine-side question is narrower and worth separating: guarantee (2) -- that a commit adding an Amendment never alters the original Decision text -- reads git history, which no function in `RFC-33`'s proposed vocabulary does. That gap is the actual finding here. | **substantive** |
> | 2026-11-02 | Unblocked: `RFC-33` was Accepted; maintainer decision 2026-11-02. `Blocked-on` cleared; `Status` stays `Planned`. **Why:** `narrative-field.stale` flagged the reference once `RFC-33` reached a terminal status, and the maintainer decided the dependency no longer holds. | **substantive** |
> | 2026-11-04 | Re-phased from Phase 0 to Phase 1; `Status` unchanged. Not needed to replace the adopter's linter. **Why:** maintainer decision of 2026-11-04 setting the Phase 0 exit (urzua governs its own repo in CI with zero standing warnings, and replaces one adopter's hand-written linter, which is then deleted); the exit is the adopter's linter deleted and urzua's own repo clean in CI, and this work is on neither path, so it moves out of Phase 0. | **substantive** |
> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. Derived from this record's What and Why; `Status` unchanged. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-11-20 | Partly delivered by `section.decided-body-changed` (`MILE-350`): on a `--base` run a decided ADR whose Decision text is altered, an amendment edited after it was added, and an added section whose heading is not a dated `## Amendment (YYYY-MM-DD)` are reported, with fixtures for each and for a compliant ADR. **Remains:** an undated amendment already in an Accepted ADR is not reported on a whole-corpus run (the rule judges what a diff changes), and the rule is not declared in `.urzua/config.yaml`, a protected path, so "urzua's own ADRs pass it" is open; `Status` stays `Planned` with no `Realized-by`. **Why:** the same mechanism as `MILE-350`, the half of this milestone that reads the merge base's copy. | **structural** |
> | 2026-12-10 | Partly delivered by `section.amendment-dated`, an opt-in rule that reports, on the file as it stands and with no `--base`, a decided record whose `##` heading matches `amendment_marker` and no `appendable_sections` pattern, with unit tests and `amendment_dated_integration.rs` fixtures for an undated amendment, a compliant one and an undecided record. Run read-only against this repository's `docs/` with the rule declared at `error`, it examined 145 decided records and raised 1 finding: `RFC-27`'s `## Amendment, 2026-11-08: ...`, which is dated but not in the `Amendment (YYYY-MM-DD` form, so no ADR is reported. **Remains:** declaring the rule in `.urzua/config.yaml`, a protected path, so "urzua's own ADRs pass it" is open; the `RFC-27` heading would need a waiver or a decision on its form first. `Status` stays `Planned` with no `Realized-by`. **Why:** the whole-corpus half that `section.decided-body-changed` (`MILE-350`) cannot judge, because it reads only what a diff changes. | **structural** |
