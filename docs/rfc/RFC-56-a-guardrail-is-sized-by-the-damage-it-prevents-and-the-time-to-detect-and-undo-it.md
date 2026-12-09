---
Stable-Id: 01M9DE16JMZ6E0W37YPDR3RYQ5
Status: Accepted
Date: 2026-12-09
Accepted-on: 2026-12-09
Author: beauwilliams
Supersedes / Superseded-by:
Deciders: beauwilliams
---
# 56 — A guardrail is sized by the damage it prevents and the time to detect and undo it

## Summary
urzua's guardrails are sized by risk, not by what an agent could in theory do: each one is weighed by
the damage the act would do and the time it takes to notice and undo it. A refusal at write time is
kept only where undoing the act is expensive or where the act removes the means of noticing it; every
other act is reported and reverted. The proposal states this as the harness's threat model, which no
record states today, and re-weighs the three places where the design refuses more than that model
asks for.

## Motivation
The records already lean this way, piecemeal:

- The harness reference calls the local guard "a guard for the normal case, not a security boundary"
  (`docs/reference/agent-harness.md`).
- `RFC-2`'s non-goals aim at "raising the cost of a careless mistake, not defeating a determined
  adversary".
- `SPEC-8` calls the drift check "a guard for honest merges, not a defence against a hostile branch".
- `ADR-71` relies only on CI as the guarantee, and `ADR-110` refuses the merge, never the edit.
- `ADR-89` lists the routes an agent still has past the guard, and the maintainer accepted that risk
  ("We just need to clearly document this for now and accept the risk", 2026-11-05).
- This week the maintainer kept the org-admin bypass with the risk accepted (decision 1873) and
  deferred a separate Unix user for agents (decision 1875). An agent runs as the developer's own user
  and can reach the developer's credentials, so a local refusal never stops a determined agent.

Three designs refuse more than that model asks for:

1. `ADR-107`: a hook that cannot run urzua blocks, with no key, flag or variable that turns it off.
2. `ADR-89`: `on_unjudged: deny` takes no override. A broken `authority` table therefore refuses the
   agent's edit to `.urzua/config.yaml`, the one file that would repair it.
3. `ADR-89` section 4: an edit-tool write to any of the protected paths is refused, while a Bash write
   to the same path is only reported afterwards. The refusal adds friction and no protection the
   report does not already give.

The milestones that plan more lockdown are `MILE-277` (a host sandbox for shell writes), `MILE-216`
(a distinct agent identity with code owners) and `MILE-389` (approval by a hardware key). Each would
be built without evidence that report and revert has ever failed.

## Proposal
1. **The threat model.** The harness defends against a careless or confused agent, not a hostile one.
   An agent that sets out to get past it can, and the design says so rather than implying otherwise.
2. **The sizing rule.** A guardrail refuses at write time only when at least one of these holds:
   - undoing the act is expensive or impossible: a release cut, a published artifact, a merge to the
     default branch;
   - the act decides something on a person's behalf: a decided `Status`, an acceptance, a waiver that
     silences a gate;
   - the act disables the means of noticing it: the gate itself, the post-command check, the override
     log.

   Anything else is reported where the person will see it (the post-command check, `check`, the pull
   request) and reverted by an ordinary commit.
3. **The re-weighing**, each a later ADR amendment for the maintainer to accept or reject:
   - `ADR-107`: a hook that cannot run reports that it did not run, in place of blocking. The merge
     gate in CI still fails closed, so nothing lands unjudged.
   - `ADR-89` `on_unjudged`: the default becomes report-and-allow for edits, and stays deny for a move
     to a gated status.
   - `ADR-89` section 4: the edit-time refusal narrows to the paths that fall under the sizing rule
     (the gate's own workflow and configuration, the override log, the harness lock). The other
     protected paths are reported, and `diff.decider-required` still holds the merge.
4. **Evidence before more lockdown.** `MILE-277`, `MILE-216` and `MILE-389` wait on `COND-0009`, an
   observed case where an agent's misuse got past report and revert.

## Amendment (2026-12-09): the three open questions are answered

The maintainer answered each open question on the org status page on 2026-12-09:

- A misused waiver is not an act that silences a gate: it is reported and reverted like other acts,
  since CI lists every waived finding and the waiver shows in the pull request's diff. Decision 2128:
  "b: no, report and revert it like other acts".
- `harness status` should count how often each guard fired, so the sizing can be measured: filed as
  `MILE-411`. Decision 2129: "a: yes, file a milestone".
- Whether a report reaches the person fast enough with no pull request open is tracked as
  `COND-0010` and decided when a real case happens. Decision 2130: "c: open it as a condition and
  decide when it happens".

## Open questions
- Is a misused waiver "an act that silences a gate"? A waiver record is ungated today (`ADR-89`).
- Should `harness status` count how often each guard fired, so the sizing can be measured and not
  only argued?
- Does a report reach the person fast enough when no pull request is open (a local-only branch)?

## Non-goals
- Defending against a hostile agent or a compromised developer machine.
- Changing who decides: the maintainer still accepts records and merges protected changes.
- Removing CI's merge gate, which is where the guarantee lives (`ADR-71`).

## References
`ADR-71`, `ADR-89`, `ADR-107`, `ADR-109`, `ADR-110`, `RFC-2`, `SPEC-8`, `MILE-216`, `MILE-277`,
`MILE-389`, `COND-0009`; the maintainer's decisions 1873 and 1875.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Draft`. **Why:** the maintainer's input relayed by central on 2026-12-09, asking that guardrails follow realistic risk: "is it actually a risk?", not "can it be done?"; acceptance is the maintainer's. | **structural** |
> | 2026-12-09 | Amendment added: the three open questions are answered (`MILE-411`, `COND-0010`). **Why:** the maintainer's decisions 2128, 2129 and 2130 (org status page, 2026-12-09), quoted in the amendment. | **structural** |
