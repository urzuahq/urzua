---
default: minor
closes: [MILE-375]
---

`diff.decider-required` takes `require_evidence: expected`, and `urzua check --base` takes `--actors-expected`. Under `expected`, a gated change with no actors file is an error only on a run marked with the flag, the pull-request run whose actors file could not be written, and stays `info` on a merge-queue run, a local `check --base` and the pre-commit hook, where the finding says the rule is `expected` and the run was not marked. `true` and `false` are unchanged. A pull request cannot weaken the base revision's setting: the stricter of the two applies, `false` below `expected` below `true`. The gate action does not pass the flag yet, so a workflow that wants `expected` today runs `check --base --actors-expected` on its pull-request runs.
