---
Stable-Id: 01MB12HDF3RXS3P13X2WEAQBBJ
Status: Fixed
Found-in: 0.5.3
Realized-by: test:rust/crates/urzua-cli/tests/write_durability_integration.rs@sha256:1463078dc176c4a04fd2e665b79d744f896363e37d2ed108806e939c60bbfeb9, test:rust/crates/urzua-io/src/folders.rs@sha256:6d9221f43355aaf92a082c61914d331b40ae78a34fc32a2384b184db8c8ab593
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

**The fix.** Each folder in which a command renamed or removed a file, or made a folder, is synced once, after the last
write and before the report. The same trace now ends with one sync for each of the three folders, then the report. A
folder that cannot be synced is named in a `folder-not-synced` warning; the files are in place, so the status and the exit
code stay as they are. A command that panics reports `not-run` and exits without the sync, so what it had written is as
uncertain as before.

One sync for each folder, not for each file, because of the cost. The same command over the same records, five runs
each, medians: 11.5 s before, 21.1 s with a sync after every rename, 10.9 s with one for each folder. The last is within
the spread of the runs before it (9.7 to 13.4 s). With a folder for each record there is nothing to save: over 1000
records in 1000 folders the command took about 25% longer in one measurement and 6% in another, on a busy machine whose
runs ranged from 3.2 to 4.8 s before the change.

## Why nothing caught it

The tests of the write stop a write part way and look at the file. Every reader sees a rename at once, synced or not, so
no test that reads the file back can tell the two apart. The tests of this fix read a line that a test build writes down
for each folder sync it made. Others close the folder to reading: the write still succeeds there and the sync does not.

## References

- The tests in `Realized-by`, and the acceptance case `a-folder-that-cannot-be-synced-is-said`.
- `SPEC-8`, "The folder is synced before the report", which also says what is not covered.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-29 | Filed `Fixed`, with its tests in `Realized-by`. **Why:** a trace of 0.5.3's write shows no sync of the folder. | **structural** |
> | 2026-12-29 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/write_durability_integration.rs@sha256:567ab3fb19ce, test:rust/crates/urzua-io/src/folders.rs@sha256:9f1f7ea7bdfe Reason: both integration tests fail on the binary built from main, which reports no folder it could not sync, and pass on the fix; the unit tests of folders.rs show one sync for each folder and a second try for one that failed **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-29 | Adds removals, folders a command makes, a failure whose second try succeeds, file systems without a folder sync, the panic, and the cost with one folder for each record. **Why:** the review of the fix; its tests had shown that a folder was opened and not that it was synced. | **substantive** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/write_durability_integration.rs` 567ab3fb19ce -> 1463078dc176, `rust/crates/urzua-io/src/folders.rs` 9f1f7ea7bdfe -> 8741abdb8896. Reason: write_durability_integration.rs: tests added that read which folders were synced and in what order, for migrate, init, hooks and harness; the earlier tests are unchanged; folders.rs: keeps the first error of a folder whose sync failed, passes over a file system with no folder sync and a folder that is gone, notes the folder above each one a command makes, and writes down each sync in a test build (BUG-328). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/folders.rs` 9f1f7ea7bdfe -> a26a50a7ca1d. Reason: folders.rs: the first rename in a folder also removes the temporary files a stopped command left there, for a command that holds the lock; what is synced, when, and what is said of a failure are unchanged (BUG-329). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-io/src/folders.rs` (Realized-by) 8741abdb8896 and a26a50a7ca1d -> 6d9221f43355; the new hash is the merged file's, which is the pinned file as merged by hand in the working tree, because git could not merge the two re-pinned commits of it automatically. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
