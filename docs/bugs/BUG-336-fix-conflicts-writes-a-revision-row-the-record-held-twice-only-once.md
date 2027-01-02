---
Stable-Id: 01MBASZSD3593P42SHS6NHJZAS
Status: Fixed
Found-in: "0.5.6"
Realized-by: test:rust/crates/urzua-core/src/conflicts.rs#a_row_a_side_holds_twice_stays_twice@sha256:f85ddae608eddb4306623bf53f6c585c45909c10e2c993c29385a07f1186ad10
Implements:
---
# 336 — fix --conflicts writes a revision row the record held twice only once

## What was wrong

A revision log can hold the same row twice. When `urzua fix --conflicts --apply` resolved such a record, it wrote the
row once: the rows both sides had, and those of the side kept in place among themselves, were compared by text and
each text was kept once. The result then had one row fewer than the side its commit is judged against.

**The fix.** The rows of the side kept in place are all kept, and a row of the other side is added for each copy that
side has beyond those.

## Why nothing caught it

The tests of `fix --conflicts` merge logs whose rows all differ, and no rule compared the rows of a record with its base.
`revision-log.row-removed` (`MILE-313`) does, and reports the copy this command would lose.

## References

- The test in `Realized-by`.
- `MILE-313`: run over this repository's own history, its rule names one record that lost a copy of a row in a merge:
  `MILE-194` in commit `5bf820c94`. Whether this command or a person wrote that merge is not recorded.
- `SPEC-8`, the rows `fix --conflicts` keeps.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2027-01-02 | Filed, with its test in `Realized-by`. **Why:** found while building `MILE-313`, by reading which commands rewrite a revision log; the test fails on the old code and passes with the fix. | **structural** |
> | 2027-01-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-core/src/conflicts.rs#a_row_a_side_holds_twice_stays_twice@sha256:f85ddae608ed Reason: Pinned the test that fails on the old ordering of rows and passes with the fix. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
