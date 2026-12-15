---
Status: Planned
Stable-Id: 01M1YJGWJP6SWNNWQ0Z6AX7YQ9
Phase: '1'
Track: roadmap-tracking
Blocked-on: —
Priority: P2
---
# 37 — Extend urzua check to validate README's own links

## What

Teach `urzua check` to scan markdown links in root-level docs (`README.md`, `CONTRIBUTING.md`,
`CHANGELOG.md`) against the real corpus, resolving them the same way `pointer.resolution` already
resolves `Implements:`/`Derives-from:` -- so a renamed, renumbered, or deleted ADR/RFC/spec that a
root doc references by inline citation or markdown link is caught, not silently stale.

## Why

Record-to-record cross-references (`Implements: ADR-4`) are already validated by
`pointer.resolution`. The ~15 inline ADR/RFC references in README.md are not -- they're prose in a
file `urzua` doesn't treat as a record at all, so a rename here goes uncaught exactly the way a
record's own dangling pointer used to before this project built a check for it. Found live while
reviewing README for staleness after the ADR-36 filename-convention rename and the `MILE` prefix
change, both of which already required a manual sweep of README's own citations.

## Done means

- `urzua check` resolves ADR, RFC, spec, milestone and bug citations and markdown links in the root documents (`README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`) the way `pointer.resolution` resolves `Implements:`.
- A planted renamed, renumbered or deleted target is reported with the file and line.
- The documents are declared in `.urzua/config.yaml`.
- A declared document that does not exist is reported.
- Urzua's own README is examined with zero unwaived findings.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|

> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. Derived from this record's What and Why; `Status` unchanged. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-12-10 | Partly delivered: the rule `document.resolution` reads the documents its `documents` option declares, resolves record citations and relative links, reports a dangling one with file and line, and reports a declared document that is not tracked and present. **Remaining:** (1) the declaration in `.urzua/config.yaml`, a protected path an agent does not write, which the maintainer adds once a release knows the rule: `document.resolution: {level: error, documents: [README.md, CONTRIBUTING.md, CHANGELOG.md], external_ids: [RFC-822, RFC-4122, <the sample range>]}`, where the range is one entry, the `RFC` prefix, a hyphen and `4000..4999` (written out here without the prefix and number adjacent, since this record's own `citation.resolution` would read it as a cited id); `CHANGELOG.md` cites a sample id range, which the maintainer decided is declared under `external_ids` ("you can declare a range, I guess", user message in the URZUAHQ CENTRAL thread, 2026-12-10). (2) When that lands, `NOT_YET_RELEASED` in `rust/crates/urzua-cli/tests/own_config_integration.rs` drops `document.resolution`, and the 5 records pinning `.urzua/config.yaml` (`MILE-56`, `MILE-80`, `MILE-90`, `MILE-177`, `MILE-178`) are re-pinned. (3) The zero-unwaived-findings run over this repository's own documents. `Status` unchanged; no `Realized-by` until delivered. | **structural** |
