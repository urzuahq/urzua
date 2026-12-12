---
default: minor
closes: [MILE-419]
---

The urzua-gate action passes `--actors-expected` to `check --base` on every pull-request run, with `actors` on or off, so `require_evidence: expected` fails a gated change closed when the actors file is missing; a merge-queue run passes nothing. The action's `version` must now be `v0.4.23` or later: an older release rejects the flag and the gate reports it could not run.
