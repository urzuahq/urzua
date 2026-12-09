---
default: minor
closes: []
---

A configuration can declare an evidence category beyond `test`, `code`, `spec` and `record` by naming it as a tier's `evidence` under `embodiment.tiers` (for example `- {state: Evaluated, evidence: result, claims_built: true}`). Every record type may then cite it in `Realized-by` (`result:results/eval.json`), pinned like any locator: a resolving one lifts the record to that tier, editing a pinned one is drift, and urzua reads the file without running it. A `Realized-by` locator whose prefix neither a built-in nor a declared category names is now an `embodiment.locator-exists` finding (`locator-category-unknown`) that names the prefix; before, an unknown prefix after a comma ran into the previous locator's path. Any lowercase `name:` after a comma now starts a new entry, so a path containing `,name:` reads as two entries. `urzua fix --pin` gives such a locator its first pin, as it does a `code:` or `test:` one. A configuration that declares no further category reports as before.
