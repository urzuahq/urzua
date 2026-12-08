---
Stable-Id: 01M9AZH28500BPNCMA2DPQSEJH
Status: Open
Found-in: "A review of the records gate in .github/workflows/checks.yml on main at 357ec5e1, 2026-12-08"
Realized-by:
Implements:
---
# 265 — The records gate judges diff.decider-required with the pull request's own build, so a pull request can change the rule and pass its own authority gate

## What was wrong

The `build` job in `.github/workflows/checks.yml` builds urzua from the pull request and runs the
records gate (`.github/actions/urzua-gate`, `binary: rust/target/release/urzua`) with that build.
`diff.decider-required` is the check that a gated status move or a protected-path change was made
or approved by a decider (`ADR-89` section 4). Its code (`rust/crates/urzua-core/src/rules/decider.rs`,
`authority.rs`, the actors handling in `urzua-cli`) lives under `rust/`, which is not a protected
path. A pull request could therefore change that code so the rule reports nothing, and in the same
pull request change a protected path or move a record to a gated status. The gate would judge it
with the changed rule and pass.

Reproduced on a disposable worktree of main at 357ec5e1: `decider_required` changed to drop every
finding, `.github/workflows/ci.yml` given one extra line, and the ADR at `Proposed` moved to
`Accepted`, with an actors file naming a non-decider author. The pull request's build reported 0
`diff.decider-required` findings and exited 0; the build of main reported the protected-path change
and the gated move as errors and exited 1.

The `gate-released` job does not cover this: it runs the pinned v0.4.7 release over that release's
own corpus, not over the pull request's diff.

## Why nothing caught it

The gate was designed to self-host: urzua's own CI judges its records with the binary it just
built, which is right for every rule except the one that decides who may change the gate. The
decider table is read from the base revision (`authority.decider_table: base`) and the head's
rule settings cannot loosen the base's, but both protections are code in the build being judged.
Nothing ran the rule from a build the pull request could not change.

## References

- The fix is a CI change under `.github/`, a protected path, so it arrives as a patch the
  maintainer applies: a `ci.yml` job, `authority-base`, required by `ci`, that on a pull request
  and in a merge queue builds urzua from the base branch, loads the base branch's
  `.urzua/config.yaml`, and runs `check --base origin/<base> --rules diff.decider-required
  --actors FILE` on the head checkout. The verdict script (`.github/scripts/base-authority-gate.sh`)
  is taken from the base branch, fails when the rule did not run or the check could not run, and
  blocks only on unwaived non-info `diff.decider-required` findings.
- A head configuration the base build cannot parse is never loaded by that job; changing it is a
  protected-path change the job reports.
- What remains outside it is the accepted risk of `ADR-89` section 4: a pull request that changes
  its own workflow is run with that workflow.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Initial record, `Status: Open`. **Why:** the fix is a protected CI change the maintainer applies; the record stays `Open` until it is on main. | **structural** |
