---
default: minor
closes: []
---

A hook that cannot get a verdict from urzua now reports and lets the action through (`ADR-114`). The git hooks `urzua hooks install` writes, the line it prints, the pre-commit framework entry and `urzua hooks run` print the agent CLI contract's `not-run` report, one JSON object on stderr, when urzua is missing, cannot start, dies without a report or cannot run its check, and let the commit or push through under `hooks.on_not_run: warn` (the default). The editor hook's fallback, when urzua cannot run in a governed session, lets the edit through with that report instead of refusing every edit, and no longer reads the configuration as text. CI's gate is unchanged and still fails closed.

`harness.guardrails.protected-paths.refuse_at_edit` names the protected paths an agent's edit is refused at; an edit to any other protected path is allowed and reported after it by the post-command check, and `diff.decider-required` still asks a decider before merge. The files the harness keeps are always refused. Undeclared, every protected path is refused as before.
