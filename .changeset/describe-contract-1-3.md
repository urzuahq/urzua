---
default: patch
closes: [MILE-370]
---
`urzua describe` now reports agent CLI contract 1.3 (`contract_version` `"1.3"`) and declares `cannot_run: report` for each of its hook commands (`harness hook`, the `harness run` commands and `hooks run`): a hook that cannot run urzua prints the contract's `not-run` report and lets the action through, and CI's merge gate still fails closed (`ADR-114`). No hook behaviour changes; `describe` states what the hooks already do.
