---
Stable-Id: 01MB14VQCMMRSC44JPPK7CY7HJ
Status: Fixed
Found-in: 0.5.3
Realized-by: test:rust/crates/urzua-cli/tests/lock_holder_integration.rs@sha256:c7a877b8ce61ed9a1d618a60c6fadf98a282b4a6ed1a489d903b70e589f4ca7a, test:rust/crates/urzua-io/src/lock.rs@sha256:8b2d2b187c2e2cd0e332bc76544d6c69c65fdfb0b277cd16acfcb81179644c4c, test:rust/crates/urzua-io/src/process.rs@sha256:1d7a1c0340547605811fdf896c09bf36ad5ebf097d1675a143b44bc44d50c872
Implements:
---
# 329 — The lock of a stopped command does not say who held it

## What was wrong

A command that writes records and is killed between its writes leaves two things: the lock `.urzua/cache/fix.lock`, which
was an empty file, and a temporary file beside the record it was writing. The next command refused with "already exists --
another `urzua fix --apply` may be running; remove it if that's not the case".

- Seven commands take that lock: `fix --apply`, `fix --rebaseline`, `fix --pin`, `fix --conflicts`, `reverify`, `supersede`
  and `migrate`. The message named one of them whichever had been stopped.
- It did not say that a change may be half written. `supersede --apply`, killed before its second write, left the link on
  one of the two records. The same command run again finished it correctly, and nothing told the reader to do that.
- The temporary file stayed for good. `check` does not read it as a record and did not mention it, not even after
  `git add -A` had staged it.

**The fix.** The lock records the command, its process id, when that process started and when the lock was taken. The
refusal says these, says whether the process still runs, and says how to go on: look at what was written, remove the
file, and run the command again for what is missing. The folder and the arguments of the stopped command are in the file
and not in the message, because anybody can commit such a file. No command removes another's lock. The next command that holds the lock and writes in a folder removes from it the
temporary files whose process is certainly gone, and says so. `check` warns when git tracks or has staged one.

A process id is reused, and it means nothing on another machine or in another container. The lock and the name of the
temporary file therefore carry the start time and a hash of the place too, and where these cannot be compared nothing is
concluded and nothing is removed.

A lock can be released between the look at the file and the look at the process. The first version of this fix then called
a command stopped that had ended normally: 17 of 504 refusals with 24 loops of `fix --conflicts --apply` over 40 seconds,
and 474 more did not say who held the lock. The command now reads the lock again and tries for one that was released. The
same run gave 71 refusals, and none called a finished command stopped. A refusal can still name nobody: a lock is created
empty and filled a moment later, and in a longer run 95 of 2043 refusals met one that was empty. That message says that
the lock may belong to a command that is starting now.

## Why nothing caught it

The tests of the lock planted an empty lock file and asked only that the next command refuse. None killed a command, so
none showed what is left or what a reader needs in order to go on.

## References

- The tests in `Realized-by`, and the acceptance case `a-lock-left-by-a-stopped-command-names-it`.
- `SPEC-8`, "A corpus-level lock"; `ADR-20`, which left a stopped command's lock as a known gap.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-29 | Filed `Fixed`, with its tests in `Realized-by`. **Why:** reproduced on 0.5.3 by killing `supersede`, `migrate ids` and `migrate filenames` at a chosen rename. | **structural** |
> | 2026-12-29 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/lock_holder_integration.rs@sha256:24c73cc021cc, test:rust/crates/urzua-io/src/lock.rs@sha256:2deaa93bed1a, test:rust/crates/urzua-io/src/process.rs@sha256:1d7a1c034054 Reason: all four integration tests fail on the binary built from main and pass on the fix; the unit tests of lock.rs and process.rs show what is said and kept where a process cannot be known to be gone **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-29 | Adds the released lock, the advice on what to run again, and what is read of a file anybody may have written. **Why:** the review of the fix. | **substantive** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/lock_holder_integration.rs` 24c73cc021cc -> 538e4f072a68, `rust/crates/urzua-io/src/lock.rs` 2deaa93bed1a -> e76c15e99d0a. Reason: lock_holder_integration.rs: the tests expect the changed wording, the folder and the arguments in the lock file, and a forged lock that is not printed; what they do is unchanged; lock.rs: a lock released while it is looked at is tried for again and never called stopped, only a short regular file is read, the refusal names a command from a fixed list and says to run it again for what is missing, and removed temporary files are named from the repository (BUG-329). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: git-config, actor: agent): re-pinned `rust/crates/urzua-cli/tests/lock_holder_integration.rs` 538e4f072a68 -> cb36580853af, `rust/crates/urzua-io/src/lock.rs` e76c15e99d0a -> e41dc871b629. Reason: lock.rs: a lock with a character or a line name urzua does not write is refused as one that does not say who took it, and that message says again that the command may be starting now; lock_holder_integration.rs: the forged lock comes first in its list and the test expects that hint. What this record claims of them still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/lock_holder_integration.rs` cb36580853af -> c98f3fe7fd93. Reason: lock_holder_integration.rs: adds a test that a command which writes without the lock leaves a stopped command's temporary file, and the test of the temporary-tracked notice also expects the advice to make sure that no urzua command is running; the other tests are unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-30 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/lock_holder_integration.rs` c98f3fe7fd93 -> c7a877b8ce61. Reason: lock_holder_integration.rs: the lock of a killed and of a running command is now also tested where the system does not say whether a process runs, and the temporary files are a test of their own that needs Linux; on Linux every check there was is still made. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lock.rs` e41dc871b629 -> 8b2d2b187c2e. Reason: lock.rs: the lock's folder is found by own_file, which refuses a link; how the lock is taken, read and released is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
