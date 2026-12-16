---
default: minor
closes: []
---
`urzua new` now drafts the first option of a header field whose template line lists options, such as `> Priority: P2 | P0 | P1 | P3` giving `Priority: P2`. A line lists options when it has two or more `|`-separated parts that are each a single word and none is template text (a placeholder word, `<value>`, a backticked token, `RFC-NNNN`); prose containing a `|` still leaves the field empty. A field with a declared vocabulary takes the first option only if the vocabulary lists it. The status field, the other relation-role fields (embodiment, supersession) and any field a status `require` or `forbid` rule names never take an option. An option default is a starting value: `new` lists it in `option_defaults`, `explain --types` shows it under the type's template, and `header.scaffold-mismatch` and `harness record finish` let the author change it.
