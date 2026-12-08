---
default: minor
closes: [BUG-261]
---

# `init` never prompts, and `waive` and `new` write nothing to stderr

`urzua init` without `--types`, in a repository with no record directory, refuses with `urzua init --types adr` as its next action whether or not a terminal is attached; the interactive menu is removed. `urzua describe` no longer declares standard input for `init`.

`urzua waive` and `urzua new` no longer copy their notices (the identity used in place of `--by`, a missing type directory or `extra_dirs` entry, a failed pull-request ref fetch, the narrowing warning) to stderr. The same notices are in the report's `notices`, as before. A caller that read them from stderr reads `notices` instead.

`urzua fix --pin --apply --remove` removes the only locator of a waived Done-means item's evidence clause together with the clause, instead of refusing it. Before, there was no attested way to retire the evidence of a waived item whose code was deleted.
