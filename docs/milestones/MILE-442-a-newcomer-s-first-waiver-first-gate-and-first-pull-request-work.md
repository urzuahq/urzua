---
Stable-Id: 01MAM6FKMZDNX0CV9X0JPPFQXD
Status: Planned
Phase: '1'
Track: discoverability
Priority: P2
Target: 2027-01-08
Implements:
Blocked-on: null
---
# 442 — A newcomer's first waiver, first gate and first pull request work

## What

The steps a newcomer takes right after `urzua init` work, or say what to do next: draft a waiver for what cannot be
fixed today, gate who may accept a record, and merge the pull request that brings urzua in.

## Why

A setup run on urzua 0.5.1 stopped at each; all three were reproduced on 2026-12-24.

| Step | What happens | Judged |
|---|---|---|
| `urzua waive --from-report`, as `docs/reference/adopt.md` advises | "unrecognized record type 'waiver'", no next step. `init` writes no waiver type, and `init --types` has no built-in one | a gap: the guide sends the reader to a refusal |
| A gate on accepting an existing record | refused at load: "the type 'adr' declares no statuses, so `to` can name none". `init` does not infer statuses from the records | the refusal is right, since the gate would hold nothing; what is missing is the statuses, which `init` has just read |
| The pull request that adds the configuration, opened by someone outside its decider group | `diff.decider-required` fails: the base has no table, so the pull request's own is used (`ADR-89`), and the new configuration is a gated path | by design: who may decide is being set, and a decider has to agree. The guide does not say so, nor that an approval counts only when `authority.evidence` lists `pr-approver` |

## Done means

- `urzua init --types` has a built-in `waiver` profile with its template, and a repository that adds it drafts, fills in and applies a waiver that `check` honours; shown by a test.
- `urzua waive --from-report` in a repository with no waiver type names the command that adds one as `next_action`, and `urzua init` says in a notice that it wrote none; shown by a test for each.
- `urzua init` on existing records proposes `statuses.values` from the statuses it read, says which records have none, and leaves which of them mean accepted to the person; shown by a test, with one over records whose statuses disagree in spelling.
- The refusal of a gate on a type with no statuses names the key to add and the values the records use; shown by a test.
- `docs/reference/adopt.md` says how the pull request that adopts urzua passes: a decider opens it, or approves it with `pr-approver` in `authority.evidence`, or the gates come in a second pull request.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Initial record, `Status: Planned`, with release R3's target. **Why:** a setup run on 0.5.1 stopped at each of the three steps. Its fourth finding is `BUG-316`, and records with no header are `MILE-441`. Priority and target are the filing agent's, for the maintainer to change. | **structural** |
