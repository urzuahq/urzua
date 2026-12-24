---
default: minor
closes: [BUG-318]
---
Security: a base name has to mean one thing. A short name that more than one ref answers to, or a ref and an abbreviated commit id, is refused (exit 2); the error lists them and the full name to pass. This holds for every command and hook that takes a revision.

A full ref (`refs/remotes/origin/main`) and a whole commit id always mean what they say. Use one of them in scripts and workflows.
