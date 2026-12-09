---
Stable-Id: 01M9CDPHZ3Q73Q97HZYGA20A7G
Status: Open
Found-in: delivering `MILE-254` in pull request 720 on 2026-12-07, whose code evidence had to stay pinned to whole files instead of the two functions that carry the claim
Realized-by:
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
