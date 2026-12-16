---
default: patch
closes: []
---

The scheduled status-drift example in `docs/reference/ci.md` leaves a finding a waiver covers out of its `drifted` list, as the job already did not fail on it, and pins `v0.4.29`, a release that carries finding `detail`.
