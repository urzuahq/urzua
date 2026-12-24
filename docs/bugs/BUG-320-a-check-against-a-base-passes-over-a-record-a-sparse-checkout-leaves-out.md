---
Stable-Id: 01MAN2PTX0R5V2DKB69RE46V18
Status: Fixed
Found-in: "the review of pull request 928"
Realized-by: test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_record_git_leaves_out_of_the_checkout_is_refused_in_a_local_run@sha256:6cfca16a5a2a05e74857779864a2fa99f373091b6283dfff25e8277cd3e11f80, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_record_deleted_by_hand_and_another_file_left_out_are_judged_as_before@sha256:6a269899c30de49b6af4b26275c62c2b0a85fa54b0ba1e7e026c28c3f2b5ebc1
Implements:
---
# 320 — A check against a base passes over a record a sparse checkout leaves out

## What was wrong

git can be told to leave a committed file out of the checkout, which is how a sparse checkout works, and it then lists no
change of that file. A `check --base` run with no actors file judged the records it found and did not refuse, so a record
that was left out was not judged. A run with an actors file refused already.

**The fix.** Every `--base` run is refused (exit 2) when a record the commit holds was left out, naming the record and
`git sparse-checkout disable`. A record deleted by hand is still an edit and is judged as a deletion, and any other
file left out refuses nothing.

## Why nothing caught it

The test of a sparse checkout ran with an actors file only.

## References

- The tests named in `Realized-by`.
- Acceptance case `a-record-git-leaves-out-of-the-checkout-is-refused`.
- `SPEC-2`, "What is judged is what is committed"; `BUG-319`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed with its fix. | structural |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_record_git_leaves_out_of_the_checkout_is_refused_in_a_local_run@sha256:6cfca16a5a2a, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_record_deleted_by_hand_and_another_file_left_out_are_judged_as_before@sha256:6a269899c30d Reason: the tests of a record left out and of a replaced directory failed on the engine before the fix and pass on it; the test of a record deleted by hand passed before too and holds that it is still judged as a deletion **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
