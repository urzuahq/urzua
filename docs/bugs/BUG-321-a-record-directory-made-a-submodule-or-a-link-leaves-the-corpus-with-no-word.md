---
Stable-Id: 01MAN2PW53YYEGTA96KZBCAXCY
Status: Fixed
Found-in: "the review of pull request 928"
Realized-by: test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_record_directory_the_change_makes_a_submodule_or_a_link_is_said@sha256:770e7ab2a063951eae8fd0ad489beeab1fb0777b17c07160911a67901ecf59c4, test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_replaced_directory_is_said_before_the_change_is_committed@sha256:c11f4471fff7b3e812e6511f931101923e05f20dc79c384abf4fc37a539c9145, test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_place_is_looked_up_whatever_its_name_holds@sha256:3e7c9cb81d43ba5e3fe368f9485a8e4da4dab1170aaa5dcb6b9808d6dd7b913e
Implements:
---
# 321 — A record directory made a submodule or a link leaves the corpus with no word

## What was wrong

git lists no file below a submodule or a symbolic link. When a change makes a directory of records either, the records
in it are no longer read. They count as deleted, and a gate on deleting one still applies, but nothing said that a
whole directory had left the corpus or why.

**The fix.** A `check --base` run gives a `record-directory-replaced` warning notice that names the directory and says how
many records the merge base held in it. It refuses nothing and adds no finding.
It is given when the submodule or the link is committed or staged, whether or not the submodule's directory is there, and
for a link that is only made and not staged. A repository made in place of the directory and not staged as a submodule
is not told apart from deleted records, which the `missing-record` notice names.

## Why nothing caught it

No test put a submodule or a link where records had been.

## References

- The test named in `Realized-by`: a submodule, a link, a link above the record directory, and a change that also moves
  the record type.
- The tests of the change not yet committed and of what a name may hold.
- Acceptance case `a-record-directory-made-a-submodule-is-said`.
- `SPEC-2`, "A record directory made a submodule or a symbolic link".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed with its fix. | structural |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_record_directory_the_change_makes_a_submodule_or_a_link_is_said@sha256:770e7ab2a063 Reason: the tests of a record left out and of a replaced directory failed on the engine before the fix and pass on it; the test of a record deleted by hand passed before too and holds that it is still judged as a deletion **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-25 | The notice is given for a link not yet staged and where the submodule's directory is missing, and no place's name stops the run. **Why:** the review of pull request 936. | **substantive** |
> | 2026-12-25 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_replaced_directory_is_said_before_the_change_is_committed@sha256:c11f4471fff7, test:rust/crates/urzua-cli/tests/submodule_pointer_integration.rs#a_place_is_looked_up_whatever_its_name_holds@sha256:3e7c9cb81d43 Reason: each of these tests failed on the build before this change and passes on it (the review of pull request 936) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
