---
Stable-Id: 01MAKNASV24K9WFS1P8690DKPH
Status: Fixed
Found-in: "main at eebbc70a3; every release with `acceptance.in_session: ask`"
Realized-by: test:rust/crates/urzua-cli/tests/harness_ask_in_session_integration.rs#a_write_another_gate_covers_under_another_name_is_not_put_to_the_person@sha256:fbdc3ddf703d1397027b9d6c8882b104ca23973e94109d12c605ab9af4e792cf
Implements:
---
# 314 — In-session asking puts one name of a write to the person when another gate covers the file it lands on

## What was wrong

With `acceptance.in_session: ask`, an agent's edit that moves a record to a gated status is put to the person instead
of being refused. One write can have several names in the repository: its text, the place a `..` after a link leads
to, the file at the end of its links, and a file it is hard-linked to. The edit gate stopped at the first name a gate
covers. When that name was a gated status move, the person was asked about it, and nothing said that the write lands
on a file another gate reserves:

- `docs/adr/ADR-6-c.md` is a link to `ci/x.md`, `ci` is a protected path, and the file holds a proposed record. An
  agent's Write that sets `Accepted` asked "ADR-6 moves from Proposed to Accepted"; a yes wrote the protected file.
- `sub/../docs/adr/ADR-1-a.md`, where `sub` links to `ci/in`: the person was asked about ADR-1, and the write went to
  `ci/docs/adr/ADR-1-a.md`.
- A record hard-linked to a file under `ci`: the same.

A person in one gate's group was so made to answer for a path another gate reserves, without being told.

**The fix.** The person is asked only when no other name of the write is gated. Otherwise the edit is refused, and the
refusal names the other file and its gate. An edit whose names agree is asked about as before.

## Why nothing caught it

The tests of the in-session question use records that are plain files under their plain paths, and the tests of links
and hard links run without the mode, where stopping at the first denial changes only the wording.

## References

- The test named in `Realized-by`: the three shapes above, and two plain spellings that are still asked about.
- Acceptance case `a-gated-move-written-through-a-link-to-a-protected-file-is-refused-not-asked`.
- `ADR-102`, amendment of 2026-11-17, for the mode; `BUG-312` for the names of a path.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed with its fix, found by the second security review of pull request 928. | structural |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/harness_ask_in_session_integration.rs#a_write_another_gate_covers_under_another_name_is_not_put_to_the_person@sha256:fbdc3ddf703d Reason: the test asks about a record that is a link, a hard link and a .. path to a protected file and is refused; on main each is put to the person **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
