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

A second run, on a real GitHub repository, went further and found two ways a broken record still gets in:

| Step | What happens | Judged |
|---|---|---|
| `urzua init --types` in a repository with no records, then the guide's "errors block" | almost every rule is written as `warn`, so a broken record passes until each rule is raised by hand | a gap: `warn` spares an adopter's old records, and here there are none |
| The gate fails on a pull request | it can be merged anyway, because the check is not required in the host's settings, and nothing says so | a gap: `doctor` makes no network call and cannot read that setting, but it can say that it matters and how to look |

## Done means

- `urzua init --types` has a built-in `waiver` profile with its template, and a repository that adds it drafts, fills in and applies a waiver that `check` honours; shown by a test.
- `urzua waive --from-report` in a repository with no waiver type names the command that adds one as `next_action`, and `urzua init` says in a notice that it wrote none; shown by a test for each.
- `urzua init` on existing records proposes `statuses.values` from the statuses it read, says which records have none, and leaves which of them mean accepted to the person; shown by a test, with one over records whose statuses disagree in spelling.
- The refusal of a gate on a type with no statuses names the key to add and the values the records use; shown by a test.
- `docs/reference/adopt.md` says how the pull request that adopts urzua passes: a decider opens it, or approves it with `pr-approver` in `authority.evidence`, or the gates come in a second pull request.
- `urzua init --types` in a repository with no records writes the rules that find a broken record as `error`, and leaves at `warn` those that only advise; adopting existing records still proposes `warn`. Shown by a test that takes a fresh repository, breaks a record in each way those rules cover, and sees `check` exit 1.
- `urzua doctor`, where the configuration has a rule that can fail the run, says in a notice that a failing gate stops a merge only when the host requires that check, and that urzua cannot see the setting; `docs/reference/ci.md` gives the command that reads it on GitHub. Shown by a test for the notice.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Initial record, `Status: Planned`, with release R3's target. **Why:** a setup run on 0.5.1 stopped at each of the three steps. Its fourth finding is `BUG-316`, and records with no header are `MILE-441`. Priority and target are the filing agent's, for the maintainer to change. | **structural** |
> | 2026-12-24 | Added two items to **Done means** and their findings to **Why**: rule levels in a repository with no records, and a gate whose check the host does not require. **Why:** the first setup run on a real GitHub repository let a broken record through both ways. | **substantive** |
