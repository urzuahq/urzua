---
Stable-Id: 01M7CAFWXCEGEFGQXWG7S1ZYXR
Status: Fixed
Found-in: 'an external review of urzua, items 2.1 and 4.1 (2026-11-14)'
Realized-by: test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs@sha256:0e3520943d5cc519e1d9f07e40f25bf2fc62b5cfcb2a4557ad5611969e1357c0, code:rust/crates/urzua-cli/src/discovery.rs@sha256:5a8888b9efbebccac9caba4d1c3435f40c469be9aeec7d4486a48064528ca61f, code:rust/crates/urzua-core/src/rules/identity.rs@sha256:471a4f6b2c63cb217eee716251ea4b45cdc8aedfa636cb341019ff9017b50a0b
---
# 195 — A record symlinked outside its type directory is read, so moving a record out of the governed tree and leaving a link hides its status from the gates

## What was wrong

A tracked record file that was a symlink was read through the link, whatever it pointed at. Two consequences. A non-decider could land an Accepted record in two pull requests: the first moves a Proposed record out of its governed directory and leaves a symlink in its place (no status changes, so no gate fires), the second sets `Status: Accepted` in the moved copy, a path no record type governs and no gate names, while the link now reads as an Accepted record. And a link to a file outside the repository was read and, by `urzua export`, published; only `export` guarded against that, so `check`, `fix` and the MCP tools followed the link.

## Why nothing caught it

The gates judge a record by the path it is tracked at and assumed the file at that path was the record. The one guard (`export`'s) was local to one command instead of in the shared session load, and no test moved a record out of the governed tree and edited the moved copy.

## References

Fixed by the rule `identity.record-symlink-escapes` (`ADR-89`, amendment of 2026-11-14): on at `error` for every configuration (a configuration may lower it or turn it `off`, which raises a warning notice on every `check`), it refuses any record that is a link, a same-directory alias or chain included, in the shared session load; `check` reports a blocking, unwaivable finding and every other command that loads the records exits 2 naming the file. `urzua new` does not load them: it takes its number from file names, so it writes the new record though another one is a link, and reads nothing through that link. No gate depends on it.

- `the_two_pr_symlink_attack_is_blocked_at_both_steps` reproduces the two-pull-request attack end to end, and `the_same_directory_alias_attack_is_blocked_at_both_steps_on_base_and_whole_runs` the same attack with the moved copy left in the record's own directory.
- `every_other_corpus_command_refuses_the_escaping_record_naming_it` runs `graph`, `export`, `fix`, `explain` and `migrate ids`, not each command that loads the records.
- The acceptance case `a-record-symlinked-out-of-its-directory-is-refused` tags this bug.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-14 | Filed and fixed in one pass. **Why:** an external review reproduced a non-decider landing an Accepted record through a symlink; the fix is in the same pull request. | **substantive** |
> | 2026-12-28 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs@sha256:0e3520943d5c, code:rust/crates/urzua-cli/src/discovery.rs@sha256:69baef84e564, code:rust/crates/urzua-core/src/rules/identity.rs@sha256:471a4f6b2c63 Reason: escaping_records in discovery.rs finds every governed path that is a link and identity.rs reports it at error; later changes widened it to linked directories, folders and links held as plain files. The test file plays the two-pull-request attack, blocked at both steps, and a link outside the repository; all its tests pass **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/discovery.rs` 69baef84e564 -> 5504bb7181d6. Reason: discovery.rs: gains temporary_tracked_notice, which names the temporary files of a stopped command that git tracks; which files are discovered and read as records is unchanged (BUG-329). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/discovery.rs` 5504bb7181d6 -> 3b1cc9148d6a. Reason: discovery.rs: the text of the temporary-tracked notice says to make sure that no urzua command is running before the file is deleted, and its comment says why; which files are discovered and read as records is unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-30 | Says that the commands that load the records refuse a link, where it said every other command does, and lists what each test covers. **Why:** run on a repository with a linked record, `urzua new` exits 0 and names no link; it reads no record, so `SPEC-2`, which names the commands that load the corpus, was right. | **substantive** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/discovery.rs` 3b1cc9148d6a -> 5a8888b9efbe. Reason: discovery.rs: load_config passes a configuration error through gate_statuses, which adds the statuses in use to the refusal of a gate on a type with none; which files are discovered and read is unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
