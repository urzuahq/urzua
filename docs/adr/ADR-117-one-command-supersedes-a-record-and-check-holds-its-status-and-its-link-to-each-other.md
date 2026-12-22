---
Stable-Id: 01MAF658QG3SP2KW7EBXKBA84A
Status: Proposed
Date: 2026-12-22
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
---
# 117 — One command supersedes a record, and check holds its status and its link to each other

## Context

The maintainer asked on 2026-12-22 (decision 4618): "Yes, we should add superseded. It absolutely needs to be
in there. We need to be able to supersede decisions." Tested on scratch repositories the same day, with urzua
0.4.30, superseding a decision works by hand and is half checked:

| Step | Today |
|---|---|
| An ADR or RFC can move from `Accepted` to `Superseded` | yes |
| A link written on one side only | reported by `relation.supersession-reciprocity`; `urzua fix` writes the other side |
| Both links written, and the replaced decision still reads `Accepted` | not reported |
| A decision reads `Superseded` and names no replacement | not reported |
| One command that does it | none; `fix` says the status is a separate step |
| A new adopter (`urzua init`) | gets the `Superseded` status, but no link field and no rule |

`SPEC-2` says a supersession claim binds only once the claiming record is accepted. The code reads no status,
so a proposal that names what it would replace is an error today.

A milestone has the same want from the other side. `ADR-96` computes its status from its items, so if later
decisions replaced every item of a delivered milestone, no status would fit it: `Done` disagrees with the
items, and `WontDo` says the work was never done. No milestone here is in that state. The label is asked for
because it is the honest one, not because a record is stuck.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. A command, `urzua supersede`, with one key per type and one rule (chosen) | One step for a person or an agent; the status and the link can no longer disagree; every name comes from configuration | A new command and a new key |
| B. Extend `urzua fix` | No new command | `fix` writes what it can compute. That one decision replaces another is a choice, not a computation (`ADR-15`) |
| C. An option on `urzua new` | Handy when filing | The status moves later, at acceptance; it cannot link two records that exist |
| D. The checks alone | Smallest | Still several hand edits, which is what was asked to go away |

## Decision

In the context of records replaced by later ones, facing a link and a status that are edited by hand and can
disagree unnoticed, the maintainer asked for superseding to be a first-class step, and this record proposes
option A, to make it one command that `check` can hold to account, accepting one more command and one more
key.

**1. The key.** A type declares which status means replaced: `statuses.superseded`, for example `Superseded`.
Without the key, the command refuses that type and names the line to add, and the rule does not run.

**2. The command.** `urzua supersede <OLD> --with <NEW>` previews. `--apply`, with `--reason`, writes:

| NEW is | On NEW | On OLD |
|---|---|---|
| not decided yet | the link and a log row | nothing; the report says `pending` |
| accepted | the link, if missing | the link, the status, and a log row with the reason |

So a decision never reads `Superseded` because of a proposal, and a rejected proposal leaves no trace on it.
Running it again changes nothing. It writes both files or neither. It refuses, writing nothing, when a record
is not found, NEW is rejected, OLD already names another replacement, OLD's declared transitions do not allow
the move, or `authority` gates the move and the person is not in the group. It works with one two-way field
and with a declared pair of fields, and migrates neither.

**3. The check.** One rule, `relation.supersession-status`, an error, on where the key is declared:
an accepted replacement whose replaced record does not read superseded; and a superseded record that names no
replacement that was ever accepted. `relation.supersession-reciprocity` starts doing what `SPEC-2` says: a
proposal's one-sided link is information, not an error. `MILE-127` chose a warning for a pending claim in a
declared pair; here it is one level lower, because every proposal that replaces something has one, and a
repository that blocks on warnings could not file any. A pair may choose that level too. Where one field serves both directions, the
superseded side is the old one; if neither side is, the finding shows both possible commands and does not
guess.

**4. Milestones.** A type whose status is computed from items may declare
`statuses.delivery.items.superseded`: a status, one of its `success` ones, and a waiver category. `urzua fix`
moves a finished record there when every item is waived with that category, and `check` reports, unwaivably,
the status on a record whose items do not say so. `urzua supersede` refuses such a type and points to `fix`.
This repository's milestones use `Superseded` with `superseded-by-decision`.

**5. Default.** **On for new adopters, opt-in for existing ones.** `urzua init` already writes a `Superseded`
status for ADRs, RFCs and PRDs that an adopter can neither link nor check; it will also write the two link
fields, the key and the rules. Nothing old can break there. An existing configuration changes only when its
owner adds the key; `urzua doctor` suggests it where a link field exists without one. The milestone status
stays opt-in for everyone, since the milestones `init` writes have no computed items.

**Who may do it is unchanged.** Moving a decision to `Superseded` is the maintainer's. An agent runs the
command when the maintainer asked, with their words as the reason.

## Reversibility

Easy for the rule and the key, which a configuration drops. The command is harder to take back once adopters
script it. Records it wrote stay valid: they hold ordinary fields and log rows.

## Consequences

- A replacement is still two changes, as `Proposed` then `Accepted`: the first runs the command while filing,
  the second runs it again after acceptance. `check` fails if the second is forgotten.
- The three supersessions in this repository (`ADR-7`, `ADR-28`, `ADR-29`) already satisfy the new rule.
- `MILE-422` builds part 4. `MILE-43` is narrowed to the command, and `MILE-333`, the missing link
  fields in `urzua init`, is delivered with it. `MILE-332` found that a replaced record can stay accepted; the
  rule answers that case in place of the option it proposed.
- `.urzua/config.yaml` gains the keys, by the maintainer's Apply.
- With one two-way field, a supersession written backwards passes `check`: nothing in the records says which
  side is new. Two fields do, which is why `init` writes two.
- A shell command that moves a decision's status is easier to run than a hand edit. The gate and the recorded
  reason apply, and it stays within the shell-write risk the maintainer has accepted (`SPEC-19`).
- Left out until someone needs them: superseding several records at once, undoing, repointing citations of the
  old record, and `urzua new --supersedes`.

## References

- Decisions 4426 and 4618 (the maintainer, 2026-12-22).
- `ADR-15`, `ADR-72`, `ADR-79`, `ADR-89`, `ADR-96`; `SPEC-2`, `SPEC-3`; `MILE-43`, `MILE-127`, `MILE-287`,
  `MILE-332`, `MILE-333`, `MILE-422`.
- Two independent design proposals, from different models, preceded this text. Both chose a new command, one
  key and one rule, on by default for new adopters. Leaving the old record untouched while the new one is only
  proposed, and pointing milestones to `fix`, came from the first; writing both files or neither, and the
  recorded reason, from both.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-22 | Filed `Proposed` with option A. **Why:** the maintainer answered decision 4426 on the org status page on 2026-12-22: "(a) Superseded". That decision says its answer "becomes an ADR draft for you to accept", so accepting this record is the maintainer's next act. | **structural** |
> | 2026-12-22 | Rewritten before it reached main, and widened from the milestone status to superseding any record. The first text said `MILE-62` had no passing status; that is false, since it is `Done` with evidence on its sixth item. **Why:** the maintainer's answer to decision 4618, "We need to be able to supersede decisions"; the review of pull request 907 found the false premise. | **structural** |
