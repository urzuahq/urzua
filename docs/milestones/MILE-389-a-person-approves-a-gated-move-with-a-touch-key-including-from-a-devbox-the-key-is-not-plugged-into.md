---
Stable-Id: 01M8SRRTA52BS3CSXHZJ7955Z8
Status: Planned
Phase: '1'
Track: accountability-identity
Blocked-on: —
Priority: P3
---
# 389 — A person approves a gated move with a touch key, including from a devbox the key is not plugged into

## What

A person can approve a gated status move with a hardware touch key (an `-sk` SSH key or a platform key such as the Secure Enclave), and that approval counts as evidence, including when the agent runs on a remote devbox and the key is plugged into the person's laptop.

## Why

Under decision 627 (d) the answer given in the agent's chat gates only the session, and the GitHub approval is the evidence in CI. The maintainer wants a touch key as well, and named the problem it has to solve. Relayed verbatim by the org orchestrator on 2026-12-01: "I'd love to use the touch key actually, right? But you know, my dev box doesn't have a touch key. So how do I approve the things happening on the dev box, right? So that's a problem, of course. It would be really cool though."

Two findings from the parked build on branch `engine/session-approval-evidence` (head 8448e665) apply here:
- A touch proves that someone was present, not that they read what they approved, because the key does not show what it signs.
- Only urzua's own question route can be signed. The host's permission prompt never shows the hook whether the person approved or declined.

## Open question

How the key reaches the devbox. The candidates are a forwarded `ssh-agent` holding an `-sk` key or a platform-held key, or a signing request sent to the laptop and answered there. Each needs an answer to which machine shows the person what is being approved, and what stops an agent on the devbox from using a forwarded agent for something else.

## Done means

- A gated move on a devbox, approved by a touch on a key that is plugged into a different machine, writes evidence that the records gate in CI accepts, and the same move without the touch is refused. A test over a real `ssh-keygen` `-sk` or stand-in key shows both.
- `urzua doctor` names the configured key, says whether it is a touch key, and says whether it is reached through a forwarded agent.
- The person sees the record, the move and the repository before they touch the key, on the machine where they touch it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer's words above, relayed verbatim by the org orchestrator on 2026-12-01, filed at the orchestrator's request as planned work, not built. | **structural** |
