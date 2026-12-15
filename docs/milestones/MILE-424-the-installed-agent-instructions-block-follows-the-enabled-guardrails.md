---
Stable-Id: 01M9HC9N316P1CWNZ281QB482M
Status: Planned
Phase: '1'
Track: harness
Implements: ADR-89
Blocked-on: "MILE-395, held: fix in urzua only if it corrects a defect in shipped behaviour, otherwise it waits for the kit"
Priority: P3
---
# 424 — The installed agent-instructions block follows the enabled guardrails

## What

`urzua harness install` and `update` write the agent-instructions block from the guardrails the
configuration enables, so a repository whose `acceptance` guardrail is off, or whose `authority`
declares no type gate, is not told "Do not accept or reject a record yourself".

## Why

The block is copied verbatim from `rust/crates/urzua-cli/bundle/instructions.md`, whatever the
configuration says. This repository turned the `acceptance` guardrail off and removed its `adr` and
`rfc` type gates (`ADR-89` and `ADR-102`, amendments of 2026-12-11, the maintainer: "Yeah can we just
remove the agents can't move an ADR or RFC"), and its `AGENTS.md` says an agent may make that move when
asked; the regenerated block still forbids it. A sentence that only holds for one configuration,
written into every repository, is the hardcoded assumption the config-driven thesis rules out.

## Done means

- With `acceptance` off, or no type gate in `authority`, `urzua harness install` writes a block with no
  instruction against moving a record's status, and a test shows the line present with the guardrail
  on and absent with it off.
- `urzua harness status` reports the block as current after the configuration changes and `update` runs,
  in this repository's own checkout.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-11 | Filed as Planned. **Why:** found while removing this repository's ADR and RFC type gates at the maintainer's instruction of 2026-12-11 ("Yeah can we just remove the agents can't move an ADR or RFC"): the installed block contradicts the amended `AGENTS.md`. | **substantive** |
> | 2026-12-15 | `Blocked-on` set to hold this on `MILE-395`; `Status` unchanged. **Why:** the harness is moving to agent-harness-kit and new harness features in urzua are frozen except fixes (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."); this item is built in urzua only if it corrects a defect in shipped behaviour (central's answer 5 on 2026-12-15: "315 and 424 count as fixes only if they correct a defect in shipped behaviour; otherwise they wait for the kit."), otherwise built in the kit. | **structural** |
> | 2026-12-15 | `Blocked-on` rewritten to lead with `MILE-395`; `Status` unchanged. **Why:** the previous wording put prose before the ID, so the tool parsed no edge and the hold was invisible to `urzua graph` and `urzua roadmap` (filed as `BUG-290`). | **structural** |
> | 2026-12-15 | Deliberately no `Depends-on: MILE-395`; `Status` unchanged. **Why:** it can be fixed in urzua if it corrects a defect in shipped behaviour, so the kit is not what it waits for; the hold stays an explanatory `Blocked-on` edge (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."). | **structural** |
