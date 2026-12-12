---
default: patch
closes: [BUG-245]
---

The `urzua-gate` action reports a blocking result again. GitHub runs its `run urzua check` step with `bash -e`, so a check that exited 1 ended the step before it recorded its exit code: the findings, annotations, step summary and pull request comment were skipped, and an earlier passing comment stayed in place. The step now records every exit code, a step that cannot start is reported `NOT RUN` and fails the verdict, and `report findings` runs after a failed step. Re-pin the action to this release to get the fix.
