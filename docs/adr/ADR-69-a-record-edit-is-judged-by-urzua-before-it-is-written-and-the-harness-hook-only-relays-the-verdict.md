---
Stable-Id: 01M6K4FNPS6S867HWF3HN5Q5CC
Status: Accepted
Date: 2026-11-04
Accepted-on: 2026-11-04
Author: beauwilliams
Deciders: beauwilliams
Derives-from: RFC-7
---
# 69 — A record edit is judged by urzua before it is written, and the harness hook only relays the verdict

## Context

`RFC-7` proposes a pre-write hook so that an edit to a computed field is judged before it lands, and leaves open how it blocks, what it does when it cannot judge, and who owns the derivation. This repository has the pieces and the failures that bear on those choices.

- The computed value exists: `urzua fix` derives `Embodiment` from `Realized-by` (`ADR-15`, `ADR-20`). `AGENTS.md` asks agents to run it rather than hand-assert `Verified`, which is an instruction; `RFC-27` section 5 names the same gap for acceptance.
- The tool cannot yet be asked cheaply: `fix` is whole-corpus, has no path argument, and an editor hook must parse the whole repair list to find its own file (`MILE-159`).
- A gate that cannot run has reported success here before. A shallow checkout makes drift detection unable to see history and the run reads clean (`MILE-159`'s record of the earlier false zero, and the `fetch-depth: 0` comment in `checks.yml`); `.git-hooks/pre-commit` exits 0 with a notice when the binary is not built; the release workflow reported success for six days while preparing nothing (`BUG-27`).
- A gate that blocks too much is switched off: `MILE-99` records that a hook refusing on any finding would refuse every push today, because 61 findings are non-blocking.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. Instruction only (today) | Nothing to build | Depends on the agent remembering; the scenario `RFC-7` opens with |
| B. A hook that recomputes the value in its own code | Self-contained | A second implementation of the derivation, the duplication `SPEC-22` forbids, and the two can disagree |
| C. A hook that relays urzua's verdict for the edited file (chosen) | One derivation; the hook and `check` cannot disagree | Needs the path-scoped, prospective-content form (`MILE-159`) first |
| D. Block every edit to a record when evidence is unavailable | No unsupported claim slips through | One missing binary freezes all record edits; the hook gets disabled |

## Decision

In the context of agents editing record fields that `urzua` computes, facing an instruction that nothing enforces and a history of gates that read as success when they could not run, we decided that **a record edit is judged by `urzua` before it is written and the harness hook only relays the verdict**, to achieve an enforcement that fires whether or not the agent remembered the rule, accepting that an edit made where `urzua` cannot run is not stopped at the editor.

- **One derivation.** The hook calls `urzua` with the edit's prospective content and reads its JSON. It contains no copy of the derivation, so it cannot disagree with `check` or `fix`.
- **Blocks the value, not the work.** It refuses an edit that sets a computed field to a value other than the computed one, in either direction (claiming more or less than the evidence), and names the computed value and its evidence. Every other edit to the same record passes.
- **Cannot judge means permit, loudly.** When `urzua` is missing, reports `not-run`, or cannot read history, the edit proceeds and the hook states in output the agent sees that it did not judge. A silent pass is a defect (`AGENTS.md`, no silent no-op). The commit and CI layers still apply (`ADR-71`).
- **Override is explicit.** Proceeding past a block needs a named override whose value appears in the hook's output. It is never a silent bypass.
- **The contract is urzua's JSON.** Only a thin adapter is harness-specific. A second harness is a second adapter over the same call.
- **Not decided here.** Where an override is persisted beyond the hook's output, whom an unacknowledged block routes to, and whether other computed fields join `Embodiment`. These stay `RFC-7`'s open questions (`MILE-12`).

## Amendment (2026-11-16): the first half of a reciprocal relation is let through, naming the other half

The verdict judges one record's proposed content, and some rules need two records to agree: under a relation pair
(`relation.pair-reciprocity`) or the combined supersession field (`relation.supersession-reciprocity`), a record
that claims a relation must be named back by the other record. Judged alone, the first half of such a change was
refused because the other record did not point back yet, and the second half for the mirror reason, so the only way
to make the change was the shell, which the harness cannot stop (`MILE-287`).

The editor-hook guardrail takes `pending_pair: allow | refuse`. With `allow`, an edit whose only new error findings
are such reciprocity findings, each satisfied by one edit of another record, is allowed, and the verdict names the
record, the field and value still required, and the `urzua fix --apply --ids <record>` command that writes it. With
`refuse`, the edit is refused as before, and the refusal names the same command. Any other new error still refuses.
The acceptance and protected-path gates, `on_unjudged` and the override are unchanged, so an edit that writes the
second half and moves a record to a gated status is still refused for the status. An unmatched pair left in the
working tree is still a finding of `urzua check`, so the post-command hook reports it and pre-commit and CI block it.

The default is `allow`, accepted by the maintainer on 2026-11-16 ("pad edit switch can be on by default", dictated
for "paired edit switch"; confirmed the same day: "Yeah, it should be on by default"). This is a deliberate exception
to the `ADR-101` amendment of 2026-11-15, under which a configuration that does not declare a new key behaves as
before: a configuration that wants the earlier refusal sets `pending_pair: refuse`. The key's name, its values and
the content of the follow-up message were decided by the builder on 2026-11-16, pending maintainer review.

## Amendment (2026-12-23): accepting a replacement is let through while the old record still reads as accepted

*Status of this amendment: written by the agent that owns this repository's engine on 2026-12-23, pending
maintainer review. It is the hook's side of `ADR-117`, which the maintainer accepted that day and which does not
mention the hook.*

The amendment of 2026-11-16 lets through an edit whose only new errors are reciprocity findings and says "Any other
new error still refuses". `ADR-117` adds an error, `relation.supersession-status`, that a type opts into with
`statuses.superseded`. Where one two-way field links the records, two accepted ones are reported. The hook judges one
edit at a time, so accepting the replacement was refused because the old record was still accepted, and moving the old
record first was refused because its replacement was only a proposal. No order was left.

One more finding is therefore let through: that two linked records both read as accepted, on the edit that accepts
the record. The copy on disk must be a proposal, rejected or retired, or not exist. This holds whatever
`pending_pair` says, since `refuse` would leave no way to accept a replacement. Every other new error in the edit
still refuses, and so do linking two accepted records, taking a superseded record straight back to accepted, and a
gated status or protected path. `urzua check` reports the pair until the old record moves, so pre-commit and CI
block a commit that holds only the acceptance.

## Amendment (2026-12-23, second): when no order was left, and what else the same edit may carry

*Status of this amendment: as the one above, which it makes exact and does not change.*

- "No order was left" holds when the replacement has the lower number, as it often does across types. The finding is
  on the lower-numbered record, so accepting a higher-numbered replacement was never refused.
- "Every other new error in the edit still refuses" does not cover a missing link back, which follows `pending_pair`
  as before.

## Reversibility

Easy. The hook is configuration plus an adapter script; removing it returns to the instruction-only state with no data change. The cost of being wrong is a permissive hook that lets an unsupported value through to the commit and CI layers, or a strict one that is overridden often.

## Consequences

- An agent that sets `Embodiment` by hand is stopped at the edit, with the correct value in the message.
- The hook is only as fast as a single-file `urzua` run, so `MILE-159` is a precondition.
- Permitting when `urzua` cannot run means the editor layer is not a guarantee; that role belongs to CI (`ADR-71`).
- The override is a named, visible event, but without persistence beyond the output it is an audit trail only for as long as the transcript lives.

## References

- `RFC-7` -- the enforcement harness this builds a part of (sections 2 and 3).
- `RFC-27` -- instructions versus mechanism for acceptance.
- `MILE-159` -- path-scoped, prospective-content `fix` the hook calls.
- `MILE-178` -- the milestone that builds this.
- `ADR-71` -- the other layers this one is not a substitute for.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | Status changed from Proposed to Accepted. **Why:** Maintainer decision, 2026-11-04. | **substantive** |
> | 2026-11-16 | Amendment added: the editor hook lets the first half of a reciprocal relation through and names the other half (`pending_pair`, default `allow`). **Why:** an agent could make a paired change only through the shell (`MILE-287`). | **substantive** |
> | 2026-12-23 | Amendment added: the editor hook lets an edit accept a replacement while the record it replaces still reads as accepted, on a type that declares `statuses.superseded`; `Status` and the Decision unchanged. **Why:** with one two-way link field neither edit of a supersession could be made first (`ADR-117`, `MILE-440`), and the amendment of 2026-11-16 said any other new error refuses. | **substantive** |
> | 2026-12-23 | Second amendment of the day added: it states two sentences of the first more exactly; `Status` and the Decision unchanged. **Why:** the independent review of pull request 923 found them broader than the behaviour. | **structural** |
