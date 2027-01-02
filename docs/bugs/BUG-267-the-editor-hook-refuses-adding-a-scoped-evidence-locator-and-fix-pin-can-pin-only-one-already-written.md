---
Stable-Id: 01M9CDPHZ3Q73Q97HZYGA20A7G
Status: Fixed
Found-in: delivering `MILE-254` in pull request 720 on 2026-12-07, whose code evidence had to stay pinned to whole files instead of the two functions that carry the claim
Realized-by: 'test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#a_scoped_locator_gets_into_an_open_bug_by_the_command_the_hook_names@sha256:4b721a0a0aed3b3aa35253e172180c00f755658d1e765bebe8854bb63df85b15, test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#a_first_pin_moved_on_the_same_branch_is_followed_through_both_rows@sha256:1a3be51c080affa0e5c6f26d01d68ced1e792e3568699857ed24378cdcc32886'
Implements:
---
# 267 — The editor hook refuses adding a scoped evidence locator, and fix --pin can pin only one already written

## What was wrong

An agent cannot add a scoped evidence locator (`code:path#symbol`) to a record through the edit
tools. The editor hook judges the edit with `urzua check --stdin-path`, and an unpinned scoped
locator is an `embodiment.locator-exists` error ("scope given without a pin"), introduced by the
edit, so the hook refuses it. The error's own remedy is `urzua fix --pin --apply --ids <record>`, but
`fix --pin` pins only locators already in the record: it has no way to add one. Adding the locator
unscoped first and moving it with `fix --pin --replace OLD=NEW` was reported in pull request 720 as
refused at commit by `diff.pin-changed-unattested`, because `OLD` was itself added in the same pull
request. The only route left is a shell write, which the hook cannot see.

The same edit also gets a false `status.delivery-agreement` error on a `Done` record: "locator
rust/crates/urzua-cli/src/discovery.rs does not exist: it was read as a path", for a file that
exists. Reproduced on 2026-12-09 with main's build by piping `MILE-254` with
`code:rust/crates/urzua-cli/src/discovery.rs#files_in_record_dir` added to its first item into
`urzua check --stdin-path`. The same locator without `#files_in_record_dir` gets no error, and
written by a shell command, `urzua fix --pin --ids <record>` offers to pin it.

All of this was reproduced again on 0.5.6 on 2027-01-01, with these additions, folded in from `BUG-333`:

- A pin typed by hand is refused too, by `diff.pin-changed-unattested`, which names the same command. Run on the record as
  it is on disk, the command answers "no unpinned locator of a category --pin pins (code, test)", since the refused edit
  is not there.
- Pinning the whole file and then moving the pin does not work where the merge base holds the record: both commands
  report `applied`, and `urzua check --base` refuses the result, in one commit or in two. In a record that is new on the
  branch it passes, since 0.5.6 did not judge the pins of such a record. A commit in between counts only for a check
  against `HEAD`, as the pre-commit hook runs: the first pin is then in the base, and a pin the base holds can be moved
  once.
- What does pass: evidence that names the whole file, pinned with `fix --pin`; or a scoped locator written from the
  shell and then pinned, which teaches an agent to go round the hook.

**What a fix has to do.** The next step a refusal names must work on the record as it is on disk.

- `fix --pin` takes a locator to add and pins it in one step, and the hook's message names that. The hook stays as strict
  as it is.
- It keeps the checks `--pin --replace` has: no typed hash, no scope that matches nothing. Each needs a test.
- A file that git does not track, such as a test just written, was refused with "cannot be read" and no next step. The
  refusal says to `git add` a new file first.
- `diff.pin-changed-unattested` also accepts a first pin that is moved on the same branch: it follows the `Pinned` row
  and then the moved-pin row, both of which the tool wrote. `BUG-275` is the same gap for a pin re-pinned and then
  removed.
- On an open record the pin comes first and `Fixed` second, and the message says so: `Fixed` first is refused.

## Why nothing caught it

The tests for each piece pass on their own: the scope-without-pin error, `fix --pin` on a record
whose locators are already written, and `--replace` on a pin from an earlier pull request. No test
follows the path an agent takes to add a scoped locator, from the edit through the hook to the
commit.

## References

`MILE-254`, pull request 720. `SPEC-8` documents `fix --pin`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Open`. **Why:** found delivering `MILE-254` (pull request 720) and reproduced against main on 2026-12-09. | **structural** |
> | 2027-01-01 | Took in what `BUG-333` adds: the typed pin, the two ways that pass, the pin-then-move way tried against the base, and what a fix has to do. **Why:** `BUG-333` was filed for the same defect; this record is the older one. | **substantive** |
> | 2027-01-02 | Corrected when pinning a file and then moving the pin fails: where the merge base holds the record, not in a record new on the branch. **Why:** each case was run on main's build, with the record on the base and new, and with and without a commit in between. | **substantive** |
> | 2027-01-02 | Added the refusal of a file git does not track. **Why:** met while pinning this record's own tests, before they were added to git. | **substantive** |
> | 2027-01-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#a_scoped_locator_gets_into_an_open_bug_by_the_command_the_hook_names@sha256:4b721a0a0aed Reason: this test follows the hook's refusal to the command it names and to check --base **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#a_first_pin_moved_on_the_same_branch_is_followed_through_both_rows@sha256:1a3be51c080a Reason: this test pins and then moves on one branch, in one commit and in two **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-02 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
