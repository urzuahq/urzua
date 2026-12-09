---
default: patch
closes: [BUG-271]
---

`urzua roadmap --format html` shows a note that names a repository, such as one declaring no sequencing pair, in that repository's own entry, so a repository with no open work no longer reads the same as one with no roadmap.
