---
Stable-Id: 01M9BTVBM19Y6FQXZWHEZ59BMB
Status: Fixed
Found-in: merging `origin/main` into pull request 735's branch (`fix/bug-259-glibc-2-31`) on 2026-12-08, where both sides had appended revision-log rows to the Accepted `ADR-47` (and likewise `ADR-45`), and the pre-commit hook's `urzua check --base MERGE_HEAD` blocked the merge commit `urzua fix --conflicts --apply` had resolved
Realized-by: test:rust/crates/urzua-cli/tests/fix_conflicts_integration.rs#a_decided_records_merge_keeps_the_merged_in_rows_and_appends_this_branchs@sha256:a2a3dfc3b8bc9c67ebe8ab2a56cbfca8f136d32a008558e64265c3d8a54d3061, code:rust/crates/urzua-core/src/conflicts.rs#ordered_rows@sha256:416429e4ce7022e1cf6d59f535a3eccc394efab881762fa56d8ef85186e04987, test:rust/crates/urzua-cli/tests/acceptance/corpora/corpus-ar/expectations/a-decided-records-merge-appends-this-branchs-rows-after-the-merged-in-sides.yaml@sha256:3a67a8ba81a6b254b2f2cb6a3a1da413ceb288845935a4a1feeff193959924b9
Implements:
---
# 266 — fix --conflicts places this branch's revision-log rows before the merged-in side's newer rows

## What was wrong

When both sides of a merge appended revision-log rows to one record, `urzua fix --conflicts --apply`
kept the merged-in side's rows in its order and then placed each row only this branch had after the
last row dated on or before it. A branch row dated before a newer row of the merged-in side was
written between that side's rows. In a merge the merged-in side is `MERGE_HEAD`, and the pre-commit
hook judges the merge commit with `urzua check --base MERGE_HEAD`: for a decided record (an
`Accepted` ADR) the branch row placed among `MERGE_HEAD`'s rows reads as a row inserted into the log,
and `section.decided-body-changed` blocked the commit ("revision-log row K changed or a row was added
before it"). Moving the branch's rows after `MERGE_HEAD`'s last row let the commit through.

The resolver now keeps the rows of the side the commit hook judges against as that side has them and
appends the other side's rows after them, in that side's order, so the resolved record differs from
the judged side only by rows added at the end of its log. In a merge that side is theirs (stage 3,
`MERGE_HEAD`). In a cherry-pick and a rebase the hook judges against `HEAD`, so it is ours (stage 2):
keeping the picked commit's rows in place, as a first version of this fix did, blocked a cherry-pick
the same way.

## Why nothing caught it

The date ordering was a deliberate choice (`SPEC-8`, "Row order"), and the tests asserted it: the
merge fixture's record was not decided, so `check --base main` after the commit never ran
`section.decided-body-changed` over it. No test merged two sides' rows into a decided record and
judged the result the way the commit hook does.

## References

`ordered_rows` in `rust/crates/urzua-core/src/conflicts.rs`; the test
`a_decided_records_merge_keeps_the_merged_in_rows_and_appends_this_branchs`, observed failing with
the hook's exact finding before the fix; the test
`a_decided_records_cherry_pick_keeps_heads_rows_and_appends_the_picked_ones`, observed failing
before the cherry-pick kept `HEAD`'s rows in place; the acceptance case
`a-decided-records-merge-appends-this-branchs-rows-after-the-merged-in-sides`; `SPEC-8`'s "Row order".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 1 file-level, 2 scoped. Evidence: rust/crates/urzua-cli/tests/fix_conflicts_integration.rs#a_decided_records_merge_keeps_the_merged_in_rows_and_appends_this_branchs@sha256:a2a3dfc3b8bc, rust/crates/urzua-core/src/conflicts.rs#ordered_rows@sha256:cb0f83711a2d, rust/crates/urzua-cli/tests/acceptance/corpora/corpus-ar/expectations/a-decided-records-merge-appends-this-branchs-rows-after-the-merged-in-sides.yaml@sha256:3a67a8ba81a6 Reason: the test merges two branches' rows into an Accepted ADR and judges it against MERGE_HEAD as the commit hook does; ordered_rows keeps the merged-in rows in place and appends this branch's **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-08 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/conflicts.rs#ordered_rows` (lines 369-381) cb0f83711a2d -> 242ca74dcbf9. Reason: conflicts.rs ordered_rows: parameters renamed incoming/this -> in_place/appended and its doc says the in-place side is the one the commit hook judges against (MERGE_HEAD in a merge, HEAD in a cherry-pick or rebase); the function body's ordering is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-02 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/conflicts.rs#ordered_rows` (lines 371-385) 242ca74dcbf9 -> 416429e4ce70. Reason: ordered_rows keeps each copy of a row a side holds more than once (BUG-336); the order, the judged side's rows first, is unchanged. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
