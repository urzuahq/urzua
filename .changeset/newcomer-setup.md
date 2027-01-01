---
default: minor
closes: [MILE-442]
---
The steps right after `urzua init` now work, or say what to do next.

- `urzua init --types waiver` adds a type for waivers to a configuration you already have, without changing any other line, and `urzua waive --from-report` and `urzua init` name that command when there is none. `waiver` is also a built-in type for a new configuration. Other types that need no `relation_pairs` (`spec`, `skill`, `command`) can be added the same way.
- `urzua init` over a configuration it leaves alone says which types are already declared, or why the file does not load, and what to do, instead of advising to remove it.
- `urzua waive --from-report` says when it drafts nothing because the findings are warnings, which do not block, and how to hold a rule.
- `urzua init` on existing records writes `statuses.values` from the statuses it reads, and lists other spellings, statuses that say more than a state and records with none. Which value means accepted stays yours to declare.
- `urzua init --types` in a repository with no records writes the rules that find a broken record as `error`, so the first one fails `check`. Adopting existing records still proposes `warn`, and an existing configuration is not changed.
- A gate on a type with no statuses is still refused, and the refusal names the key to add and the statuses its records use.
- `urzua doctor` says, in a `host-required-check` notice, that a failing gate stops a merge only where the host requires the check. The guides say how to read that setting on GitHub, and how the pull request that adopts urzua passes its own gate.
