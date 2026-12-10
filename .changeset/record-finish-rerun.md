---
default: patch
closes: [MILE-347]
---

`urzua harness record finish` can now be run again on the same record. It used to forget the scaffold after `check` ran, so the second run, which the drafting commands tell you to make after fixing findings, was refused as "not scaffolded". The second run now goes through the same refusal of changed scaffold values, staging, index regeneration and `check` as the first.
