---
Stable-Id: 01MAM9FKHAD2ZHKW9HSJ20N6YV
Status: Fixed
Found-in: "the fourth review of pull request 928; also in 0.5.1"
Realized-by: test:rust/crates/urzua-cli/tests/base_name_integration.rs#a_short_base_that_names_two_refs_is_refused_wherever_they_point@sha256:4e9b545392a484dd07dfc14cdbad1a14691bf22ec1de147315fbe32efc124a16, test:rust/crates/urzua-cli/tests/base_name_integration.rs#a_full_ref_and_a_commit_id_mean_what_they_say_whatever_refs_are_called@sha256:569c065f53951b36e18cb1d43e48b57297f8b3bff2534ccd590cd6a8fcef9c7e, test:rust/crates/urzua-cli/tests/base_name_integration.rs#every_command_that_takes_a_revision_refuses_an_ambiguous_one@sha256:97a76e4cb09160553749b91b3e1876aec612aaf8b97280f44c7b259408199f87
Implements:
---
# 318 — A short base name that a tag or another branch also carries can mean the wrong commit

## What was wrong

git takes a short name such as `origin/main` as a tag or a local branch of that name before the remote branch. urzua
handed the name to git as it was given, so `--base` could mean another commit than the branch it was meant for, and
the run then judged less than the change.

**The fix.** One function turns a revision into a commit, and every command and hook that takes one uses it. A short
name has to answer to one thing: when more than one ref carries it, or a ref and an abbreviated commit id, the run is
refused (exit 2) wherever they point, and the error lists them and the full name to pass. A full ref (`refs/...`) and a
whole commit id mean only what they say, also when another ref is named like them. This repository's own scripts pass
the full ref.

## Why nothing caught it

Every fixture had one ref per name.

## References

- The tests named in `Realized-by`.
- Acceptance case `a-base-that-names-two-refs-is-refused`.
- `SPEC-2`, "Which commit `<ref>` is".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed with its fix. | structural |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 0 file-level, 3 scoped. Evidence: test:rust/crates/urzua-cli/tests/base_name_integration.rs#a_short_base_that_names_two_refs_is_refused_wherever_they_point@sha256:4e9b545392a4, test:rust/crates/urzua-cli/tests/base_name_integration.rs#a_full_ref_and_a_commit_id_mean_what_they_say_whatever_refs_are_called@sha256:569c065f5395, test:rust/crates/urzua-cli/tests/base_name_integration.rs#every_command_that_takes_a_revision_refuses_an_ambiguous_one@sha256:97a76e4cb091 Reason: each test failed on the engine before the fix and passes on it: a name two refs carry, a ref named like a commit id, and each command that takes a revision **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
