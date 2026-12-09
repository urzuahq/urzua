---
Stable-Id: 01M2WCN953GF5BXSZB5DFM2AD9
Status: Fixed
Found-in: "Round 6 of the 0.4.0 release review"
Realized-by: test:rust/crates/urzua-core/src/rules/filename.rs#an_empty_h1_skips_that_line_and_keeps_looking@sha256:0afbabb0e71ff27999c3cc4d9b4503a8018b6af7b8ba4478431f3aaa4dee4bbe
---
# 64 — An empty H1 line abandons the title scan instead of skipping it

## What was wrong

`first_h1` returns `None` when it meets an H1 line whose text is empty, which abandons the scan
rather than skipping the line.

A record whose body opens with a bare `#` and then carries a real title is reported by
`filename.title-consistency` as `no H1 title found to check against the filename's number`. If that
real title disagrees with the filename -- `ADR-7-x.md` containing `# ADR-9 - Wrong number` -- the
disagreement is never compared, and the rule reports the absence of a title instead of the mismatch it
exists to find.

The rule is declared `error` here, so the wrong message is also a blocking one.

## Why nothing caught it

`filename_title_consistency_treats_an_empty_h1_as_absent` pins the case where the empty `#` is the
only H1, and that behaviour is right. Because the fixture has nothing after it, the test cannot
distinguish `return None` from `continue` -- both pass. The abort-versus-skip distinction was never
exercised.

## References

- The existing test `filename_title_consistency_treats_an_empty_h1_as_absent`, which must keep
  passing.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 1 `test:` locator and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/filename.rs#an_empty_h1_skips_that_line_and_keeps_looking` (lines 791-804) 7f93591749a8 -> 0afbabb0e71f. Reason: Read the diff of each pinned file. filename.rs: filename_title_consistency takes the Config and, for a name-id record only, compares the declared identity.field with the name instead of an H1; identity_findings_for_type names the name-id grammar for a name-id type; tests pass Config::default() and numbered checks are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
