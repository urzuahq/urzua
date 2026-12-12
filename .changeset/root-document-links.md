---
default: patch
closes: []
---

A new opt-in rule, `document.resolution`, reads the root documents a repository declares under `documents` (`README.md`, `CONTRIBUTING.md`) and reports a cited record id that resolves to no record and a relative markdown link to no tracked file or directory, each with its file and line. A declared document that is not tracked and present is reported too, so a document that was not read never reads as a clean one.

A declared document that is a symlink or not valid UTF-8 is counted as unreadable in the rule's population and named in a warning that says which. Absolute `/…` links and HTML `<a href>` or `<img src>` are not read.
