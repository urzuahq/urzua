---
Stable-Id: 01MAN8BSR4YM99GERSFRCQHFPJ
Status: Fixed
Found-in: "main at 8159ca71f"
Realized-by: test:rust/crates/urzua-io/src/lib.rs#a_name_that_reads_as_an_answer_is_looked_up_as_a_name@sha256:7952dcf7e519a1ae709b2fc21ff97754aa3bd66276593857e95447fc01758325
Implements:
---
# 323 — A record directory whose name git repeats as part of an answer is not found

## What was wrong

urzua asks git for many directories at once, one line each, and git answers a directory it does not have with the name as
it was asked. The answer was split at spaces and lines, so a record directory whose name held a space and the word
`tree`, or a line break, was misread wherever a branch did not have it. `urzua new` then numbered from the working tree
alone, said so in a warning, and could give a number an unmerged branch had taken. The check for a number taken by an open pull
request could not run. The two lookups of a single path at a commit split their answer the same way.

**The fix.** An answer is an object only when it begins with a whole object id, which a repeated name never does, and all three
lookups read it by one function. A name with a line break is asked for on its own.

## Why nothing caught it

Every fixture named its record directories without a space.

## References

- The test named in `Realized-by`: each lookup, with names that read as an answer, where git has them and where it has not.
- Acceptance case `a-number-taken-on-a-branch-is-skipped-whatever-the-directory-is-named`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-25 | Filed with its fix. **Why:** the review of pull request 936 found a run stopped by such a name. | structural |
> | 2026-12-25 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-io/src/lib.rs#a_name_that_reads_as_an_answer_is_looked_up_as_a_name@sha256:7952dcf7e519 Reason: each of these tests failed on the build before this change and passes on it (the review of pull request 936) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
