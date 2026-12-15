---
Stable-Id: 01M8RBPGE507KJST1WY9HSPXZT
Status: Planned
Phase: '1'
Track: integrations
Blocked-on: —
Priority: P2
---
# 383 — The gate comment lists each finding level in full, as a count or not at all, as the repository declares

## What

Let a repository declare, per finding level, how the urzua gate's pull request comment shows it: listed in full, as a one-line count, or not at all. Errors are always listed in full, ahead of every other level, once a repository declares the option. The default is today's comment, and this repository then declares errors in full and every other level as a count.

## Why

The gate comment on #680 reported "256 finding(s), 1 waived" and passed. Its body was about 131 KB, and the 50 rows the comment shows (`max_rows=50` in `.github/actions/urzua-gate/render.sh`) were all `info` findings from `embodiment.locator-promotion-candidate`. #676 (239 findings) and #677 (221) looked the same. A reader has to scroll past rows that by design never block (`ADR-87`: an `info` finding never trips `fail_on`) to find what matters, and rows are ordered by rule name, not level, so an error can sit below the 50-row cut (`BUG-244`). The renderer lists every level the same way and nothing lets a repository say otherwise. The maintainer, on 2026-12-01, relayed through the org orchestrator: "we should be able to configure the levels that come out on this ... bot thing ... configure it per repo. We don't need to see like a huge comment of all the info and warn level stuff."

`MILE-209` is related but separate. It changes the `urzua check` report contract for waived findings and waits on an ADR. This milestone changes only how the gate action renders a report it already has.

## Done means

- A repository declares, for each of `warning` and `info` (the level names the report uses), whether the gate comment lists them in full, as a one-line count per level, or hides them. The declaration is an input of the gate action, documented in `docs/reference/ci.md`. A test of the renderer shows each of the three modes.
- With the option declared, `error` findings are always listed in full, ahead of every other level, so the row limit never pushes an error out of sight. A test shows an error kept when hundreds of lower findings are present. Waived findings stay a count, as today; listing them is `MILE-209`'s question.
- With nothing declared, the comment is the same as today, shown by the existing renderer tests passing unchanged; the ordering defect in the default is `BUG-244`'s.
- The gate's pass or fail, its exit code, its inline annotations and the full report it writes to the job log are unchanged. A test compares them with and without the declaration.
- A count line names its level and its number, so a hidden or counted level is never mistaken for an empty one.
- This repository's gate call that posts the comment (`.github/workflows/checks.yml`) declares errors in full and the other levels as counts (a protected-path change the maintainer makes).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer on 2026-12-01, relayed through the org orchestrator, asked for the gate comment's levels to be configurable per repository (quoted in Why). | **structural** |
> | 2026-12-01 | Review fixes: errors first applies once the option is declared, so the default stays as today; waived findings stay a count; level names match the report; the ordering defect in the default is filed as BUG-244. | **structural** |
