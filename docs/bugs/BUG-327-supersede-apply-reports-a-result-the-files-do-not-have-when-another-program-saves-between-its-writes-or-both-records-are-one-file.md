---
Stable-Id: 01MB11F2C6B8NFFZXQ4FH5SWYM
Status: Fixed
Found-in: 0.5.3
Realized-by: test:rust/crates/urzua-cli/src/commands/supersede.rs#a_save_between_the_two_writes_is_kept_and_the_report_says_what_is_left@sha256:959619036744b2c997bf55b4e20248c24b740fb165e13f2185abe7a405f4ebe8, test:rust/crates/urzua-cli/src/commands/supersede.rs#an_edit_saved_after_the_first_write_is_not_undone@sha256:e1af580e41b0a3242e3a7f9c5f0584714598fbbda04acc0d96ecdac2857cce17, test:rust/crates/urzua-cli/src/commands/supersede.rs#an_edit_saved_before_a_write_is_kept_and_refuses_both@sha256:30e8ffabaa2fca668dba7d8336bf11ed066aadf7d9369ab0b40e2f2ce342dc69, test:rust/crates/urzua-cli/src/commands/supersede.rs#a_record_that_is_gone_after_its_write_is_not_made_again@sha256:ad85fc3adc7dc1172d2773e255182b21276202afffc0baecd7cc95855286d016, test:rust/crates/urzua-cli/src/commands/supersede.rs#a_first_write_that_cannot_be_put_back_is_named@sha256:be629351618a1341cb238f170aa56859f2e0540edc526f2c384e14c848ff278d, test:rust/crates/urzua-cli/tests/supersede_integration.rs#two_records_that_are_one_file_are_refused_before_a_write@sha256:a6d4c78dacd4bb8d74f36c144fdd9c44b8ed2b876ad08dbf41cfb7ad639c4e67, test:rust/crates/urzua-cli/tests/supersede_integration.rs#hard_linked_records_each_take_their_own_edit@sha256:232369a56c28a47a51a3d4e5fbdd203ffcbfbc06ef10bb8081dc3a904603e4d5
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

**The fix.** Each write first reads its file again. A file that no longer holds what the command read is not written, and
a record already written is put back only where it still holds exactly what the command wrote. Otherwise it is left as it
is, the run is `partial-failure`, and `failed` names the record and says what to do. Two records that are one file are
refused before any write, in the preview too, whatever the rule says.

**What remains.** Other programs do not take urzua's write lock. An edit saved between the last read of a file and the
rename that replaces it is still lost. The gap is narrower, not closed.

**Hard links are not refused.** A write renames a fresh file over the record's own name, so two hard-linked records stop
sharing a file at the first write and each keeps its own edit.

## Why nothing caught it

The test of a failed second write had nothing else writing at the time, and the write lock was taken to protect the text,
though only urzua takes it. The refusal of linked records was tested with the rule on, and no test ran a command that
writes two records with it off.

## References

- The tests named in `Realized-by`, and the acceptance case `two-records-that-are-one-file-are-not-superseded`.
- `SPEC-2`, "Superseding a record"; `SPEC-8`, the lock; `ADR-117`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-29 | Filed with its fix. **Why:** both cases were reproduced on 0.5.3: the report named a result the files did not have. | structural |
> | 2026-12-29 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 7 locators pinned, 0 file-level, 7 scoped. Evidence: test:rust/crates/urzua-cli/src/commands/supersede.rs#a_save_between_the_two_writes_is_kept_and_the_report_says_what_is_left@sha256:959619036744, test:rust/crates/urzua-cli/src/commands/supersede.rs#an_edit_saved_after_the_first_write_is_not_undone@sha256:e1af580e41b0, test:rust/crates/urzua-cli/src/commands/supersede.rs#an_edit_saved_before_a_write_is_kept_and_refuses_both@sha256:30e8ffabaa2f, test:rust/crates/urzua-cli/src/commands/supersede.rs#a_record_that_is_gone_after_its_write_is_not_made_again@sha256:ad85fc3adc7d, test:rust/crates/urzua-cli/src/commands/supersede.rs#a_first_write_that_cannot_be_put_back_is_named@sha256:be629351618a, test:rust/crates/urzua-cli/tests/supersede_integration.rs#two_records_that_are_one_file_are_refused_before_a_write@sha256:a6d4c78dacd4, test:rust/crates/urzua-cli/tests/supersede_integration.rs#hard_linked_records_each_take_their_own_edit@sha256:232369a56c28 Reason: each named test judges a behaviour BUG-327 states; five of the seven were seen failing on the logic before the fix, and the put-back and hard-link ones hold what must stay true **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
