---
Stable-Id: 01MB11F2C6B8NFFZXQ4FH5SWYM
Status: Fixed
Found-in: 0.5.3
Realized-by: test:rust/crates/urzua-cli/src/commands/supersede.rs#a_save_between_the_two_writes_is_kept_and_the_report_says_what_is_left@sha256:a1a5907f3537cca5a64187373a93fc66d1b0aea2f11854a2871d66505c87e1ea, test:rust/crates/urzua-cli/src/commands/supersede.rs#a_stale_save_over_a_written_record_is_not_reported_applied@sha256:63229dc17686ccc5c09e8f54ea731e4d376ca3bd0c0a27126be21352fdafdb00, test:rust/crates/urzua-cli/src/commands/supersede.rs#an_edit_saved_before_a_write_is_kept_and_refuses_both@sha256:30e8ffabaa2fca668dba7d8336bf11ed066aadf7d9369ab0b40e2f2ce342dc69, test:rust/crates/urzua-cli/src/commands/supersede.rs#a_record_that_cannot_be_read_again_is_to_be_restored_first@sha256:2d4aa9b85a80a1f030030e9fbb107f93fa5590e4db68887f45aa8810e129ac20, test:rust/crates/urzua-cli/src/commands/supersede.rs#a_first_write_that_cannot_be_put_back_is_named@sha256:be629351618a1341cb238f170aa56859f2e0540edc526f2c384e14c848ff278d, test:rust/crates/urzua-cli/tests/supersede_integration.rs#two_records_that_are_one_file_are_refused_before_a_write@sha256:a6d4c78dacd4bb8d74f36c144fdd9c44b8ed2b876ad08dbf41cfb7ad639c4e67, test:rust/crates/urzua-cli/tests/supersede_integration.rs#hard_linked_records_each_take_their_own_edit@sha256:232369a56c28a47a51a3d4e5fbdd203ffcbfbc06ef10bb8081dc3a904603e4d5
Implements:
---
# 327 — supersede --apply reports a result the files do not have when another program saves between its writes or both records are one file

## What was wrong

`urzua supersede <OLD> --with <NEW> --apply` writes NEW, then OLD. In two cases its report was not what the files held.

- **The undo lost another program's edit.** When OLD could not be written (a read-only file), the command put NEW back
  from the text it had read. An edit another program had saved to NEW after the first write was overwritten, and the
  message was "neither record is changed". The first writes had the same gap: an edit saved between the read and the
  write was overwritten, and the report was `applied`.
- **Two names of one file.** With `identity.record-symlink-escapes: off` and OLD a symbolic link to NEW, both writes were
  reported `applied`. The file held the second one only, and read `Superseded` by itself. With that rule on, as it is by
  default, the command already refused.

When the undo itself failed, the message advised restoring the record with git, which also drops an edit that was never
committed, and `writes` still listed the edits of the record that was not written.

Two more saves made the report wrong. An editor that saved its older copy of NEW after the first write took the
command's edits out of it, and the run still said `applied`. And a record saved between the load, which the plan is made
from, and the read its edit was made in was written by the old plan: a NEW moved back to `Proposed` in that moment still
replaced OLD.

**The fix.** Both records are compared with the text the plan was made from, and each write first reads its file again. A
file that changed is not written, and a record already written is put back only where it still holds exactly what the
command wrote. After the last write each written file is read once more: a record that lost any of the command's edits is not
`applied`. In each of these cases where a record is left changed the run is `partial-failure`, `failed` names the record
and says what to do, and `writes` lists only edits the files hold. Two records that are one file are refused before any
write, in the preview too, whatever the rule says.

**What remains.** Other programs do not take urzua's write lock. An edit saved between the last read of a file and the
rename that replaces it is still lost. A save after the last look at the files can still take the command's edits out,
and the report cannot know. A record that needs no edit is compared once, before the first write. The gap is narrower,
not closed.

**Hard links are not refused.** A write renames a fresh file over the record's own name, so two hard-linked records stop
sharing a file at the first write and each keeps its own edit.

## Why nothing caught it

The test of a failed second write had nothing else writing at the time, and the write lock was taken to protect the text,
though only urzua takes it. The refusal of linked records was tested with the rule on, and no test ran a command that
writes two records with it off.

## References

- The tests named in `Realized-by`, `a_save_after_the_load_is_refused_before_a_write` in `supersede.rs`, and the
  acceptance case `two-records-that-are-one-file-are-not-superseded`.
- `SPEC-2`, "Superseding a record"; `SPEC-8`, the lock; `ADR-117`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-29 | Filed with its fix. **Why:** both cases were reproduced on 0.5.3: the report named a result the files did not have. | structural |
> | 2026-12-29 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 7 locators pinned, 0 file-level, 7 scoped. Evidence: test:rust/crates/urzua-cli/src/commands/supersede.rs#a_save_between_the_two_writes_is_kept_and_the_report_says_what_is_left@sha256:959619036744, test:rust/crates/urzua-cli/src/commands/supersede.rs#an_edit_saved_after_the_first_write_is_not_undone@sha256:e1af580e41b0, test:rust/crates/urzua-cli/src/commands/supersede.rs#an_edit_saved_before_a_write_is_kept_and_refuses_both@sha256:30e8ffabaa2f, test:rust/crates/urzua-cli/src/commands/supersede.rs#a_record_that_is_gone_after_its_write_is_not_made_again@sha256:ad85fc3adc7d, test:rust/crates/urzua-cli/src/commands/supersede.rs#a_first_write_that_cannot_be_put_back_is_named@sha256:be629351618a, test:rust/crates/urzua-cli/tests/supersede_integration.rs#two_records_that_are_one_file_are_refused_before_a_write@sha256:a6d4c78dacd4, test:rust/crates/urzua-cli/tests/supersede_integration.rs#hard_linked_records_each_take_their_own_edit@sha256:232369a56c28 Reason: each named test judges a behaviour BUG-327 states; five of the seven were seen failing on the logic before the fix, and the put-back and hard-link ones hold what must stay true **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-29 | Two more saves named, with their fix and three tests. **Why:** the review of the first fix found that a stale save was still reported `applied`, and that a record saved after the load was written by the old plan. | structural |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/supersede.rs#a_save_between_the_two_writes_is_kept_and_the_report_says_what_is_left` (lines 776-795) 959619036744 -> a1a5907f3537. Reason: the test now runs on a fixture shared with the stale-save and load tests, compares the whole message, and holds that the writes list and the missing-log notice name only NEW; it still judges a save between the two writes that is kept **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Pin moved to another locator (attested by beauwilliams, identity: gh-verified, actor: agent): `test:rust/crates/urzua-cli/src/commands/supersede.rs#an_edit_saved_after_the_first_write_is_not_undone`@sha256:e1af580e41b0a3242e3a7f9c5f0584714598fbbda04acc0d96ecdac2857cce17 -> `test:rust/crates/urzua-cli/src/commands/supersede.rs#a_stale_save_over_a_written_record_is_not_reported_applied`@sha256:63229dc17686ccc5c09e8f54ea731e4d376ca3bd0c0a27126be21352fdafdb00. Reason: a stale save over NEW was reported applied and now is not; the replaced test of a kept save is still run and is covered by a_save_between_the_two_writes **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Pin moved to another locator (attested by beauwilliams, identity: gh-verified, actor: agent): `test:rust/crates/urzua-cli/src/commands/supersede.rs#a_record_that_is_gone_after_its_write_is_not_made_again`@sha256:ad85fc3adc7dc1172d2773e255182b21276202afffc0baecd7cc95855286d016 -> `test:rust/crates/urzua-cli/src/commands/supersede.rs#a_record_that_cannot_be_read_again_is_to_be_restored_first`@sha256:2d4aa9b85a80a1f030030e9fbb107f93fa5590e4db68887f45aa8810e129ac20. Reason: the new test runs the whole command with NEW deleted, a folder or not UTF-8 and holds the advice and the writes list; the replaced one held only the deleted case **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/src/commands/supersede.rs@sha256:2c1f5f2385fa Reason: the file holds the load test this record gains; the next row narrows the pin to that test **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-29 | Pin moved to another locator (attested by beauwilliams, identity: gh-verified, actor: agent): `test:rust/crates/urzua-cli/src/commands/supersede.rs`@sha256:2c1f5f2385fa26cfa94df1262c5af8863e853f2415f3bdc58d9eed5b9173281c -> `test:rust/crates/urzua-cli/src/commands/supersede.rs#a_save_after_the_load_is_refused_before_a_write`@sha256:bffa14d6651053b2cc60a285d206bc53ed7ffffd24bfb7651e51831ba3734977. Reason: the test saves each record in turn between the load and the second read and holds that nothing is written; it was seen failing, both records written, before the comparison **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Pinned locator removed (attested by beauwilliams, identity: gh-verified, actor: agent): `test:rust/crates/urzua-cli/src/commands/supersede.rs#a_save_after_the_load_is_refused_before_a_write`@sha256:bffa14d6651053b2cc60a285d206bc53ed7ffffd24bfb7651e51831ba3734977. Reason: this pin was reached through a whole-file pin that was never committed, which the diff rule does not take as attested; the test stays, and References names it **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
