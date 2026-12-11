---
default: patch
closes: []
---

The refusals between two arguments of `check`, `explain`, `fix`, `reverify` and `waive` (`--stdin-path` with `PATHS` or `--base`, `--force`, `--by` or `--actor` without `--apply`, `--replace` without `--pin`, `--full` without `--types`, `--apply` with `--as-of`, and the rest of what `urzua describe` lists as `conflicts_with` and `requires`) are now declared to the argument parser, so `describe` reads them from it. The exit code (2), `status` (`not-run`) and `error_kinds` (`usage`) are unchanged; the `error` sentence is now the parser's, for example `argument '--stdin-path <PATH>' cannot be used with '--base <BASE>'`, and a refused `explain --full` no longer carries a `next_action`.
