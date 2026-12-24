---
default: patch
closes: [BUG-316]
---
`urzua doctor` warns when a record type lists `sections.required` while `section.required` is off, as it is until `rules:` names it: `urzua check` then reports nothing of a record without a required section, and nothing said so. The rule's default is unchanged.
