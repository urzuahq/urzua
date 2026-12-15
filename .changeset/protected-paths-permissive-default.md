---
default: patch
closes: [BUG-289]
---
The `protected-paths` guardrail lets an agent's edit that urzua could not judge through with a report by default, as `ADR-114` decided, instead of refusing it; CI's gate still judges the change and fails closed. A repository that wants the old refusal sets `on_unjudged: deny` under `harness.guardrails.protected-paths` in `.urzua/config.yaml`. `acceptance` still refuses an unjudged edit by default. An edit to a protected path that urzua does judge is refused as before.
