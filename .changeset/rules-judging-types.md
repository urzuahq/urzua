---
default: minor
closes: []
---

`urzua explain --type <name>` lists the rules that judge the type. Each entry in `rules_judging` gives the rule's `id`, its `level` and whether the configuration set it (`level_source`: `set`, with `level_at`) or it is on by default, the `declared_by` key paths with the line each is written on, and `only_under_base` for a rule that reads the type's records only on `urzua check --base`. Every rule answers which record types it judges from its own code, so the list is not worked out a second way, and `check`'s `rule-types-never-judged` notice reads the same answer. The notice is now broader: it names any listed type whose records the rule never judges, with one generic reason sentence in place of the earlier per-rule reasons. The folder-record rules, `embodiment.pin-stale` and `diff.pin-changed-unattested` now also report the records they examined, so `records_read_by_any_rule` counts them.
