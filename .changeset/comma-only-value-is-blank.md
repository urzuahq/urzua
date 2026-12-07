---
default: patch
closes: [BUG-258]
---

A header value made only of commas, such as `name: ","`, is read as blank, the same as an empty value. `field.quality` reports it on a required field, and `field.value-format` and `field.value-not-declared` no longer count it as examined while judging nothing.
