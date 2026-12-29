---
Stable-Id: 01MB12HDF3RXS3P13X2WEAQBBJ
Status: Fixed
Found-in: 0.5.3
Realized-by: test:rust/crates/urzua-cli/tests/write_durability_integration.rs@sha256:567ab3fb19ce9c5eb21e898c0ec79d99742c58d4799af6575bd0e8decefaef7d, test:rust/crates/urzua-io/src/folders.rs@sha256:a26a50a7ca1dc32167682e3468491f3caa6c7351233101fa371ed554748190ae
Implements:
---
# 328 — A command reports a write done before the folder that holds it is synced

## What was wrong

A command that replaces a file writes the new text to a temporary file, syncs that file and renames it over the old one.
The rename is a change to the folder, and no command synced the folder. After a power cut the old file could be back
although the command had reported the change as done.

A system-call trace shows the missing step. `urzua migrate ids --apply` over 3000 records in three folders made 3000
renames and 3000 syncs, each of a temporary file, and none of a folder. No power cut was simulated and no change is known
to have been lost.

**The fix.** Each folder a command renamed a file in is synced once, after the last write and before the report. The
same trace now ends with one sync for each of the three folders, then the report. A folder that cannot be synced is named
in a `folder-not-synced` warning; the files are in place, so the status and the exit code stay as they are.

One sync for each folder, not for each file, because of the cost. The same command over the same records, five runs
each, medians: 11.5 s before, 21.1 s with a sync after every rename, 10.9 s with one for each folder. The last is within
the spread of the runs before it (9.7 to 13.4 s).

## Why nothing caught it

The tests of the write stop a write part way and look at the file. Every reader sees a rename at once, synced or not, so
no test that reads the file back can tell the two apart. The tests of this fix close the folder to reading: the write
still succeeds there and the sync does not, so the report shows whether it was tried.

## References

- The tests in `Realized-by`, and the acceptance case `a-folder-that-cannot-be-synced-is-said`.
- `SPEC-8`, "The folder is synced before the report", which also says what is not covered.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-29 | Filed `Fixed`, with its tests in `Realized-by`. **Why:** a trace of 0.5.3's write shows no sync of the folder. | **structural** |
> | 2026-12-29 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/write_durability_integration.rs@sha256:567ab3fb19ce, test:rust/crates/urzua-io/src/folders.rs@sha256:9f1f7ea7bdfe Reason: both integration tests fail on the binary built from main, which reports no folder it could not sync, and pass on the fix; the unit tests of folders.rs show one sync for each folder and a second try for one that failed **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/folders.rs` 9f1f7ea7bdfe -> a26a50a7ca1d. Reason: folders.rs: the first rename in a folder also removes the temporary files a stopped command left there, for a command that holds the lock; what is synced, when, and what is said of a failure are unchanged (BUG-329). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
