---
default: patch
closes: [BUG-328]
---
A command that replaces files (`fix`, `reverify`, `supersede`, `migrate`, `index`, `init`, `refs refresh`, `harness install`, `hooks install`) syncs the folders it wrote in before it prints its report. Until now it synced each file and not the folder, so a change reported as done could be missing after a power cut. A trace showed the missing step; no lost change is known. Each folder is synced once for the whole command: `migrate ids --apply` over 3000 records takes the same time as before.

If a folder cannot be synced, the report names it in a new `folder-not-synced` warning. The files are in place then, so the status and the exit code do not change.
