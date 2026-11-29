---
Stable-Id: 01M8J8BCF2KMQWQ4JA0WZ80PCA
Status: Open
Found-in: "urzua 0.4.15, an agent session in bypassPermissions under the t3-code host on 2026-11-28, accepting ADR-106 through urzua's question"
Realized-by:
---
# 238 — An approval answered after the question expired is refused as 'another session or expired', so the cause cannot be told

## What was wrong

An agent's edit moving `ADR-106` to `Accepted` was refused, and the refusal gave the question to ask
(challenge `2bd6760068bf`). The agent asked it at 22:35:30 UTC. The person picked "Approve 2bd6760068bf"
at 23:21:37 UTC, 46 minutes later. The hook after the question tool reported "no approval was recorded:
the challenge belongs to another session or expired", and the retried edit was refused with a fresh
challenge.

The cause was expiry: a challenge in state `asked` lives `ASK_TTL` (600 seconds) from its creation
(`live`, `rust/crates/urzua-cli/src/harness/run/question.rs`). The session was the same throughout. But
`after` reports the session check and the expiry check in one message, so neither the agent nor the
person can tell which happened. The agent first read it as a session mismatch, a different defect with
a different repair.

The question the person is shown also does not say it expires, or when. On a host where the person
answers asynchronously, ten minutes can pass before they see it.

## Why nothing caught it

The session test and the expiry test share one `return refused(...)` with one sentence. No test asserts
which cause a refusal names. This is the collapse of distinct states the project tracks as a bug class
(`BUG-125`).

## Open question

Whether ten minutes is the right lifetime for an asked question, and whether the question should say
when it expires. That is a design choice, not part of the mechanical fix, which is to give each cause its
own message.

## References

`rust/crates/urzua-cli/src/harness/run/question.rs` (`after`, `live`, `ASK_TTL`); `ADR-105`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-28 | Filed as Open from a refused acceptance in an agent session; the 46-minute gap is from the session transcript's timestamps. | **structural** |
