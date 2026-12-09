---
default: minor
closes: [MILE-412, MILE-413]
---

`urzua fix --from-commit <rev>` adds and pins the evidence a closing trailer implies: the files the commit changed, classed as `code:` or `test:` by `embodiment.back-pointer-resolution`, written to each record a declared trailer names through the `fix --pin` row. It never changes a `Status`, and says so when no trailer is declared.
