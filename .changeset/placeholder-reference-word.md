---
default: patch
closes: [BUG-335]
---

A generated `Stable-Id` is no longer taken for template text when it holds four `N`s in a row by chance, about one id in 80,000. `field.quality` reported such a record as holding a placeholder, and the id was not one to change. `NNNN` counts as a placeholder only as a whole word, as in `RFC-NNNN`.
