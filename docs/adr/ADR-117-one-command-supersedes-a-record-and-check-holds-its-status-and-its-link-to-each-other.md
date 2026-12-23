---
Stable-Id: 01MAF658QG3SP2KW7EBXKBA84A
Status: Accepted
Date: 2026-12-22
Accepted-on: 2026-12-23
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
disagree unnoticed, the maintainer asked to be able to supersede decisions, and this record proposes option A:
one command does it and one rule holds it, accepting one more command and one more key. Accepting this record
accepts the command, the rule and the default; the maintainer has decided only the milestone status (part 4).

Two words, both read from a type's declared statuses. A record is **accepted** when its status is one of its
`success` ones. It **was accepted** when its status is one of those or one the declared transitions reach from
them, so a retired or superseded decision counts and a rejected proposal does not.

**1. The key.** A type declares which status means replaced: `statuses.superseded`, for example `Superseded`.
Everything below applies only to a type that declares it. An existing configuration sees no change of any
kind until its owner adds it.

**2. The command.** `urzua supersede <OLD> --with <NEW>` previews; `--apply --reason` writes. While NEW is a
proposal, only NEW is written: it names OLD, and OLD is not touched. Once NEW is accepted, or has since
been superseded itself, the same command puts the link on OLD and moves OLD to the superseded status. So no decision reads `Superseded` because of a
proposal, and a rejected proposal leaves no trace on what it would have replaced. The command completes
whatever is missing: a record already at the status but without a link gets the link, a second replacement
for the same record is added beside the first, and running it again changes nothing. It refuses a NEW that was
rejected, to move OLD for a NEW that is retired (OLD may stand again, so that is a person's call), an OLD whose declared transitions do not reach the status, and a move `authority` gates for someone
else. It links records of different types where the configuration allows it.

**3. The check.** One rule, `relation.supersession-status`, an error, reports two things:

- an accepted record whose replacement is accepted, or is itself superseded: it should read superseded. With one two-way field, where
  the sides look alike, this is two linked records that are both accepted;
- a superseded record whose links lead to no replacement. A chain is followed: A replaced by B, itself
  replaced by C, is complete when C was accepted and is not itself superseded.

An accepted record is not reported for a replacement that is a proposal, rejected or retired.
With two link fields the finding names the old side; with one two-way field it shows both possible commands and does not
guess. Every state it reports is one the command clears, or a link to remove.

`relation.supersession-reciprocity` starts doing what `SPEC-2` says for these types: the one-sided link of a
record that never was accepted is information, not an error, and `urzua fix` does not write the other side
until it is accepted. `MILE-127` chose a warning for a pending claim in a declared pair. This is one level lower, because
every proposal that replaces something has one, and a repository that blocks on warnings could not file any.

**4. Milestones** (decisions 4426 and 4618). `ADR-96` is extended: a type whose status is computed from items
may declare `statuses.delivery.items.superseded`, a `success` status and a waiver category. `urzua fix` moves a
record from another `success` status there when every item is waived with that category, and `check` reports,
unwaivably, that status on a record whose items do not say so. `urzua supersede` refuses such a type and points
to `fix`. This repository's milestones use `Superseded` with `superseded-by-decision`.

**5. Default.** **On for new adopters, opt-in for existing ones.** `urzua init` already writes a `Superseded`
status for ADRs, RFCs and PRDs that an adopter can neither link nor check. It will also write two link fields,
the key and the rules. Nothing old can break there. `urzua doctor` suggests the key to an existing adopter
whose type has a link field without it. The milestone status is opt-in for everyone, since the milestones
`init` writes have no computed items.

**Who may do it is unchanged.** Moving a decision to `Superseded` is the maintainer's. An agent runs the
command when the maintainer asked, with their words as the reason. The command cannot check that they asked:
the reason and the identity in the log row are the trace, and a type that needs more declares an `authority`
gate.

## Reversibility

Easy for the rule and the key, which a configuration drops. The command is harder to take back once adopters
script it. Records it wrote stay valid: they hold ordinary fields and log rows.

## Consequences

- A replacement is still two changes, as `Proposed` then `Accepted`: the first runs the command while filing,
  the second runs it again after acceptance. `check` fails if the second is forgotten.
- This repository's three links already satisfy the new rule: `ADR-7` to `ADR-23`, and the chain `ADR-28` to
  `ADR-29` to `ADR-45`. `ADR-23` and `ADR-45` are accepted, and no two linked records are both accepted.
- `MILE-422` builds part 4; its item asking for one such milestone here is the maintainer's to waive, since
  there is none. `MILE-43` is narrowed to the command. `MILE-333`'s missing link fields in `urzua init` come with
  it, and its other items stay. `MILE-332` found that a replaced record can stay accepted; the
  rule answers that case in place of the option it proposed.
- `.urzua/config.yaml` gains the keys, by the maintainer's Apply.
- With one two-way field, a supersession written backwards passes `check`: nothing in the records says which
  side is new. Two fields do, which is why `init` writes two.
- A shell command that moves a decision's status is easier to run than a hand edit. The gate and the recorded
  reason apply, and it stays within the shell-write risk the maintainer has accepted (`SPEC-19`).
- Left out until someone needs them: superseding several records in one call, undoing, repointing citations of
  the old record, and `urzua new --supersedes`. The exact report and refusals belong to `SPEC-2` and `SPEC-3`.

## References

- Decisions 4426 and 4618 (the maintainer, 2026-12-22).
- `ADR-15`, `ADR-72`, `ADR-79`, `ADR-89`, `ADR-96`; `SPEC-2`, `SPEC-3`; `MILE-43`, `MILE-127`, `MILE-287`,
  `MILE-332`, `MILE-333`, `MILE-422`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-22 | Filed `Proposed` with option A. **Why:** the maintainer answered decision 4426 on the org status page on 2026-12-22: "(a) Superseded". That decision says its answer "becomes an ADR draft for you to accept", so accepting this record is the maintainer's next act. | **structural** |
> | 2026-12-22 | Rewritten before it reached main, and widened from the milestone status to superseding any record. The first text said `MILE-62` had no passing status; that is false, since it is `Done` with evidence on its sixth item. **Why:** the maintainer's answer to decision 4618, "We need to be able to supersede decisions"; the review of pull request 907 found the false premise. | **structural** |
> | 2026-12-22 | "Accepted" and "was accepted" are defined from the configuration, chains and second replacements are settled, every reported state has a way out, and nothing changes for an existing adopter until the key is declared. Two independent design proposals from different models preceded this text. **Why:** the independent review of head 072ffb0 on pull request 907. | **structural** |
