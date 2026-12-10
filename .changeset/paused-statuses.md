---
default: patch
closes: [MILE-360]
---

A record type may declare `statuses.paused`: the non-terminal statuses a person writes to park work on purpose. A record in one exports `state: paused` and `ready: false`, is left off `urzua roadmap`'s ready list (it keeps its wave, and a record that depends on it still waits) and the board's Ready column, which shows it under its own Paused label and count. As a parent it is not reported by `state_disagrees_with_children` or `status.children-agreement` for finished or started children, and `children_by_state` gains a `paused` count, present only when some type declares `statuses.paused` (a configuration that declares none exports byte-identically to before); a paused child under a finished parent still counts as open. The list must be a subset of `values` and disjoint from `success`, `failure`, `progress` and `blocked`, and a violation is a load error naming the status. `urzua explain --types` lists the role. The export's `state` and `ready` do not read `statuses.blocked`.
