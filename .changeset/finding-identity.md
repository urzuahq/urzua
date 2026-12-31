---
default: patch
closes: [BUG-331]
---
The editor hook, `urzua judge` and the report after a command no longer take a new error for one the record already had. Errors are compared by what they are about and equal ones are counted: a bad value or title that differs only after its 60th character is new, and so is a second citation of a missing path. In the editor hook and `judge`, a further change to the decided text of a record that was already changed on disk is new too, unless it puts a whole section or log row back as it was accepted. An old error is no longer refused as new because its message names a line that moved (a repeated heading, keys that differ by case, a revision-log row with too many cells, a locator in a checklist item, a changed section of a decided record) or because one of several bad values in a field was fixed. The messages and the JSON of `urzua check` and `urzua judge` are unchanged.
