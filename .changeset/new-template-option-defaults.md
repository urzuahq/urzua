---
default: minor
closes: []
---
`urzua new` now drafts the first option of any header field whose template line lists options, such as `> Priority: P2 | P0 | P1 | P3` giving `Priority: P2`. A line counts as a list of options when it has two or more `|`-separated parts that are each a single word; prose containing a `|` still leaves the field empty. The status field still starts at the type's declared initial status. A repository sets a field's starting value in its own template, so the engine names no field.
