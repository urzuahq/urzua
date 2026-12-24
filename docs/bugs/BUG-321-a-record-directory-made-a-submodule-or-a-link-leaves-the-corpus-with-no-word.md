---
Stable-Id: 01MAN2PW53YYEGTA96KZBCAXCY
Status: Fixed
Found-in: "the review of pull request 928"
Realized-by: test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_record_directory_the_change_makes_a_submodule_or_a_link_is_said@sha256:770e7ab2a063951eae8fd0ad489beeab1fb0777b17c07160911a67901ecf59c4
Implements:
---
# 321 — A record directory made a submodule or a link leaves the corpus with no word

## What was wrong

git lists no file below a submodule or a symbolic link. When a change makes a directory of records either, the records
in it are no longer read. They count as deleted, and a gate on deleting one still applies, but nothing said that a
whole directory had left the corpus or why.

**The fix.** A `check --base` run gives a `record-directory-replaced` warning notice that names the directory and says how
many records the merge base held in it. It refuses nothing and adds no finding.

## Why nothing caught it

No test put a submodule or a link where records had been.

## References

- The test named in `Realized-by`: a submodule, a link, a link above the record directory, and a change that also moves
  the record type.
- Acceptance case `a-record-directory-made-a-submodule-is-said`.
- `SPEC-2`, "A record directory made a submodule or a symbolic link".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed with its fix. | structural |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_record_directory_the_change_makes_a_submodule_or_a_link_is_said@sha256:770e7ab2a063 Reason: the tests of a record left out and of a replaced directory failed on the engine before the fix and pass on it; the test of a record deleted by hand passed before too and holds that it is still judged as a deletion **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
