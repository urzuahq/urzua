---
Stable-Id: 01MAN2PTX0R5V2DKB69RE46V18
Status: Fixed
Found-in: "the review of pull request 928"
Realized-by: test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_record_git_leaves_out_of_the_checkout_is_refused_in_a_local_run@sha256:6cfca16a5a2a05e74857779864a2fa99f373091b6283dfff25e8277cd3e11f80, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_record_deleted_by_hand_and_another_file_left_out_are_judged_as_before@sha256:6a269899c30de49b6af4b26275c62c2b0a85fa54b0ba1e7e026c28c3f2b5ebc1, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_missing_record_git_takes_as_unchanged_is_refused_in_a_local_run@sha256:5229bd5efcd34e0fad6d177b7476ee1d05bb8f92a27d0c6cb26b94bae0222974, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_reason_many_records_share_is_said_once@sha256:fb5ef71c11ab2a8c63bd87ca3eee6ab21f833c4b51d91e036f2f96e6626d9e16
Implements:
---
# 320 — A check against a base passes over a record a sparse checkout leaves out

## What was wrong

git can be told to leave a committed file out of the checkout, which is how a sparse checkout works, or to take one as
unchanged (`git update-index --assume-unchanged`), and it then does not list that the file is missing. A `check --base` run with no actors file judged the records it found and did not refuse, so a record
that was left out was not judged. A run with an actors file refused already.

**The fix.** Every `--base` run is refused (exit 2) when a record the commit holds is missing in either way, naming the
record and the git command that puts it right. Many such records are said once, with five named and the rest counted. A record deleted by hand is still an edit and is judged as a deletion, and any other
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
> | 2026-12-25 | A missing record git takes as unchanged is refused too, and the refusal gives its reason once. **Why:** the review of pull request 936. | **substantive** |
> | 2026-12-25 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_missing_record_git_takes_as_unchanged_is_refused_in_a_local_run@sha256:5229bd5efcd3, test:rust/crates/urzua-cli/tests/as_committed_integration.rs#a_reason_many_records_share_is_said_once@sha256:fb5ef71c11ab Reason: each of these tests failed on the build before this change and passes on it (the review of pull request 936) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
