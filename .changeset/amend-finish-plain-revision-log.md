---
default: patch
closes: [BUG-299]
---
`urzua harness record amend-finish` finishes an amendment of a record whose revision log is not a blockquote. It counts the log's rows before (HEAD) and after with the revision-log reader `urzua check` uses, driven by the type's configured `revision_log`, instead of looking for a diff line starting `> |`. It recognises the dated amendment heading by the `appendable_sections` patterns of `section.amendment-dated`, not the literal `## Amendment (`; where that rule declares none, any added `##` heading counts. A removed or changed line, no amendment section and no new row are still refused.
