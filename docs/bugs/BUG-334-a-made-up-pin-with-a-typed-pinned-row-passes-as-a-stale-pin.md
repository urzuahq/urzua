---
Stable-Id: 01MB7DNCPYYR38Z66JJJ4W1SX1
Status: Fixed
Found-in: 'the independent review of pull request 959; reproduced on 0.5.6'
Realized-by: 'test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#a_made_up_pin_with_a_fitting_row_is_refused_and_a_re_pin_clears_it@sha256:0a461edd945a8bd7bc701c4b61736503d7f1170934368377d5180a1e9e7391d2, test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#cut_history_is_asked_for_and_not_judged@sha256:f94da9c93f9cb8d157b5252499730e8c780f40d0949aacdf2bd854c3ce35a97a'
Implements:
---
# 334 — A made-up pin with a typed Pinned row passes as a stale pin

## What was wrong

`diff.pin-changed-unattested` asks that every changed pin has a row the pinning tools write. It compares the row with the
pin, and neither with the file. Two cases, each an edit that also moves the record to `Fixed`:

| The edit adds | Editor hook | `urzua check --base` |
|---|---|---|
| a hash that no version of the file has, and a `Pinned` row typed to fit it | let through, with the warning `embodiment.pin-stale` | the same warning: exit 1 with `fail_on: warning`, as in this repository; exit 0 with `fail_on: error` |
| the file's real hash, and a `Pinned` row typed or copied by hand, naming anyone as its author | let through, nothing said | nothing said, exit 0 with either setting |

In the first case the warning says the evidence "changed since it was pinned". It was never pinned. So in a repository
that does not fail on warnings, a record can reach `Fixed` on evidence nobody hashed.

The second is a limit `SPEC-2` states ("What a typed row can and cannot do"): a typed row has the same trust as a reason
typed into the command, and the reviewer sees it. What the reviewer is not shown is that a first pin was added: the
notice `pins-replaced-or-removed` leaves first pins out.

**What the fix does:**

1. A pin added or changed since the base must match the file, at the head or at a commit of the branch. One that matches
   no version there is an error under `diff.pin-changed-unattested`, whatever the reason, and a re-pin clears it.
   - It can hit a pin that was right: after a squash, after a rebase over a changed file, or where the file was touched
     again before the first commit, the version it matched is gone. It cannot be told from a made-up one, so the message
     says that the pin matches no version on the branch, and does not call it made up.
   - A pin that matches an earlier commit of the branch, and whose file changed later, stays the warning it is.
   - Where the history between the base and the head is cut, as in a checkout of depth 2 or 3 with the base fetched, a
     missing match proves nothing. The rule asks for the full history and does not judge.
   - The editor hook refuses a pin that an edit adds or changes and that does not match the file at that moment. It lets
     the base's own pin be put back, also a stale one: that is the remedy `SPEC-2` gives for a changed hash.
   - Three things the proposal left open: the file as the merge base has it counts as a version on the branch, since a
     pin may come before the branch's first change to the file; the pins of a record new on the branch are compared too;
     and the base whose pin may be put back is the merge base with the default remote branch.
2. The copied row stays allowed, since no check can tell it from a real one without a signature. `check --base` lists
   first pins in its notice too, so a reviewer sees them.

## Why nothing caught it

The tests that run the command type a pin without a row, or a row that names another change. The rule's unit tests pair
made-up hashes with fitting rows, but the rule never reads the file, so nothing there looked wrong. This repository fails on warnings, so its own pull requests stop at the first case.

## References

- `SPEC-2`, `diff.pin-changed-unattested` and `embodiment.pin-stale`; `BUG-267`, the defect beside it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2027-01-01 | Filed `Open`. **Why:** the review of pull request 959 found both cases; they were reproduced on 0.5.6 with each `fail_on` setting. | **structural** |
> | 2027-01-02 | The proposal is stated as what the fix does, with three things it left open: the merge base's version of a file counts, a new record's pins are compared, and which base's pin may be put back. **Why:** the proposal was built as written. | **substantive** |
> | 2027-01-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#a_made_up_pin_with_a_fitting_row_is_refused_and_a_re_pin_clears_it@sha256:0a461edd945a Reason: this test types a made-up pin with a fitting row, in the hook and in check --base **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#cut_history_is_asked_for_and_not_judged@sha256:f94da9c93f9c Reason: this test checks that a checkout with cut history is not judged **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-02 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
