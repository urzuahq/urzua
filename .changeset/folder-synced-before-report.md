---
default: patch
closes: [BUG-328]
---
A command that replaces or removes files (`fix`, `reverify`, `supersede`, `migrate`, `index`, `init`, `refs refresh`, `harness install`, `update` and `uninstall`, `hooks install` and `uninstall`) syncs the folders it changed before it prints its report. Until now it synced each file and not the folder, so a change reported as done could be missing after a power cut. A trace showed the missing step; no lost change is known. Each folder is synced once at the end: `migrate ids --apply` over 3000 records in three folders takes the same time as before, and longer only where there are very many folders. `new` and `waive` do not do this for the file they create, nor `board` and `roadmap --format html` for their page.

If a folder cannot be synced, the report names it in a new `folder-not-synced` warning. The files are in place then, so the status and the exit code do not change. A file system that has no folder sync gives no warning.
