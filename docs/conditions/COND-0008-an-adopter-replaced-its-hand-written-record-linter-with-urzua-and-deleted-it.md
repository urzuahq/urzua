---
Stable-Id: 01M9A464Z6GX232943ZDWY87X0
Status: Open
---
# COND-0008 — An adopter replaced its hand-written record linter with urzua and deleted it

## Signal

Met when an adopter's repository no longer contains its hand-written decision-record linter, urzua
governs that repository in its place, and a findings diff of the two tools on the adopter's own corpus
shows no check the old linter catches that urzua misses, other than checks the adopter dropped on
purpose with the reason recorded (`SPEC-1`, criterion 3; `MILE-102`). The evidence is the anonymised
findings diff and planted-violation table in this record, taken read-only from a clone of the
adopter's repository. The adopter is not named in this repository. A person moves this record to
`Met`, naming in `Met-by` the record that shows the signal.

## Evidence

Taken on 2026-12-08, read-only, on a throwaway clone of the adopter's repository (removed afterwards),
with urzua 0.4.20. The adopter is described only as "the adopter".

### The switchover

On 2026-11-14 a single pull request in the adopter's repository:

- renamed every record to the declared `TYPE-NNNN-slug` convention with `urzua migrate filenames`;
- rewrote every header to YAML front matter with a one-off script, committed and deleted in the same
  pull request;
- declared the schema in the adopter's `.urzua/config.yaml` and recorded pre-existing debt as 111
  waivers;
- deleted the hand-written linter, its configuration file and its editor hook;
- wired urzua into CI, a pre-commit hook, a pre-push hook, the editor hook and the build's make
  target.

An Accepted decision record in the adopter's repository records the switchover and names the two
checks it dropped on purpose.

### The old linter

Recovered from the adopter's history at the commit before the switchover: a library of about 2,400
lines with about 3,500 lines of tests, run as five entry points and an editor hook.

| Entry point | Where it ran | Blocking |
|---|---|---|
| decision and proposal lint | CI, base ref passed on pull requests | errors block, warnings do not |
| specification lint | CI and pre-commit | errors block |
| embodiment audit, failing on drift | CI and pre-commit | drift blocks; a decision reference in a published path blocks |
| scope check | CI on pull requests | warn only |
| citation check (paths, issue and pull request numbers) | CI | warn only |
| editor hook | edits of decision records | blocks a stated Embodiment that disagrees with the computed one; named, logged override |

### Findings diff

The old linter cannot parse the migrated corpus, so it ran on the commit before the switchover and
urzua on the switchover commit (the same content in the migrated shape), both evaluated as of
2026-11-14. For citations, which the old code still parses after migration, both tools also ran on the
identical post-switchover tree.

| Old check (level) | Old findings | urzua rule | urzua findings | Note |
|---|---|---|---|---|
| Numbering gaps (warn) | 38 | none | 0 | Dropped on purpose (the adopter's decision record; `MILE-102`, "Consciously dropped") |
| Accepted decision with a placeholder Reviewers field (warn) | 22 | `status.required-field-missing` (at `info` for Reviewers) | 22 | the same 22 files |
| Provisional supersession or amendment link not acknowledged in the peer's pending field (warn) | 8 | none | 0 | Dropped on purpose (the adopter's decision record: urzua does not read the pending field, so it is inert) |
| Self-acknowledgement smell (warn) | 0, disabled in the adopter's configuration | none | 0 | was off |
| Every decision-lint error (filename, duplicate number, status, dates, accepted date by status, Embodiment by status, reciprocity and direction, sections, decision-statement shape, considered options, deciders, dangling reference, unknown or duplicate header key, missing header, index freshness) | 0 | see the planted table | 0 unwaived | parity |
| Every specification-lint error (sections, status, date, reciprocity, dangling Implements) | 0 | see the planted table | 0 | parity |
| Embodiment drift (blocks after a 28-day grace) | 0 drift, 8 locators in grace | `embodiment.consistency` (`drift_grace_days: 28`), `embodiment.pin-stale` | 1 pin-stale, 1 consistency (waived) | 7 of the 8 were re-pinned or amended by the switchover; the eighth is the pin-stale finding |
| Decision reference in a published path (blocks) | 0 | `boundary.published-path-reference` | 0 | parity |
| Code cites a decision that is not Accepted (blocks) | 0 | `embodiment.back-pointer-decision-accepted` | 7 (waived) | urzua only: scans more paths and spec ids |
| Cited path missing, References section (warn) | 225 before, 157 on the identical tree | `citation.path-exists` | 163 (waived) | 157 of 157 overlap, 0 old-only; 6 urzua only (directory paths, and one path the old pattern could not match); the switchover repaired the other 68 |
| Cited issue or pull request missing (warn) | not run (needs live host access) | `citation.issue-exists` | 0 | not compared by count; planted and caught |
| Dangling reference in decision prose (error) | 0 | `citation.resolution` | 15 (waived) | urzua only: also reads proposal ids and references from proposals |
| Reciprocity (decision to decision, spec to spec) | 0 | `relation.pair-reciprocity` | 1 (waived) | urzua only: a cross-type supersession the old linter never compared |
| Realized-by locator missing | 0, counted only as a lower Embodiment | `embodiment.locator-exists` | 6 (waived) | urzua only, stricter |
| Source changed without a record change (warn, diff) | diff only | `diff.source-requires-record` (`info`) | planted: caught | parity |
| Governance mixed with application source (warn, diff) | diff only | `diff.source-and-records-mixed` (`info`) | planted: caught | parity |

Totals as of 2026-11-14: the old linter reported 293 findings (68 decision-lint warnings, 0
specification, 0 audit, 225 citation): 46 are the two dropped checks, 68 citations were repaired by the
switchover, and 22 plus 157 match urzua's one to one. urzua reported 216 on the switchover commit: 23
unwaived (22 `info`, 1 `warn`) and 193 waived. **Old-only findings after the migration and the two
recorded drops: 0.**

### Planted violations

33 violations, one per old check, were planted in distinct records of a clone of the adopter's current
head, and a full `urzua check` was compared with the unplanted baseline. Every one produced a finding:

| Old check | urzua rule that fired |
|---|---|
| filename format | `filename.identity-pattern` (once staged) |
| duplicate number | `identity.collision` (once staged) |
| missing Status | `header.required-fields` |
| invalid Status (decision, spec) | `status.undeclared-value` |
| malformed date or accepted date | `date.field-valid` |
| accepted date on a status that is not accepted | `status.forbidden-field-present` |
| accepted status without an accepted date | `status.required-field-missing` |
| accepted date before the record's date (warn) | `date.field-order` |
| Embodiment on a record that is not Accepted | `embodiment.requires-accepted-status` |
| asymmetric supersession, or direction mismatch | `relation.pair-reciprocity` (a direction mismatch is two asymmetries) |
| missing required section (decision, spec) | `section.required` |
| decision-statement keyword, fewer than two considered options | `section.shape` |
| placeholder Deciders on an accepted decision | `status.required-field-missing` |
| dangling reference | `citation.resolution` |
| unknown header key | `header.field-set-consistency` |
| duplicate header key, missing header | `header.required-fields` (the parse error is reported) |
| stale index | `index.freshness` |
| dangling spec Implements (old: warn) | `pointer.resolution` (error, stricter) |
| unreciprocated spec dependency | `relation.pair-reciprocity` |
| embodiment drift | `embodiment.consistency` |
| Realized-by locator missing | `embodiment.locator-exists` |
| decision reference in a published path | `boundary.published-path-reference` |
| code cites a decision that is not Accepted | `embodiment.back-pointer-decision-accepted` |
| cited path, cited issue missing | `citation.path-exists`, `citation.issue-exists` |
| editor hook: an Embodiment edit that disagrees with the computed value | `check --stdin-path`: `embodiment.consistency`, exit 1, `blocking: true` |
| diff checks | `check --base`: both `diff.*` rules; a bad base ref exits 2 |

"Once staged": `check` governs tracked files only (`ADR-56`), where the old linter read the directory.
CI and the pre-commit hook see staged and committed files, so this differs only on a local run.

### What the evidence does not show

- **CI on every push to the default branch.** The switchover's job ran on push and pull request with
  no label or path gate, full history and the base ref passed. A CI change in the adopter's repository
  on 2026-12-08 replaced the push trigger with a merge-queue trigger, so the records job no longer runs
  on a push to the default branch, and a merge-queue run has no base ref, so only integrity checks run
  there (diff checks still run on the pull request).
- **Zero standing warnings that hold.** At the adopter's head, `urzua check` exits 0 with
  `blocking: false` and 31 unwaived `info` findings; every other finding is waived. All 111 waivers
  expire on 2027-02-05: `check --as-of 2027-02-06` is `blocking: true`, with 163
  `citation.path-exists`, 111 expired-waiver, 15 `citation.resolution`, 14 `embodiment.consistency`,
  7 `embodiment.back-pointer-decision-accepted`, 6 `embodiment.locator-exists` and 1
  `relation.pair-reciprocity` findings.
- **The current release.** The adopter pins urzua 0.4.15 in its CI and install script.
- **The adopter's own diff.** No findings-diff artifact survives in the adopter's history beyond the
  switchover pull request's description and its decision record's list of drops; the diff above is a
  reproduction.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Initial record, filed `Open`, with the anonymised findings diff and planted-violation table as evidence. **Why:** the maintainer's decision 1519 on the org status page, 2026-12-08: "a: File a condition record with the anonymised diff as evidence; MILE-102's items cite it". | **structural** |
