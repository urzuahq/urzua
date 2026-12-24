---
default: minor
closes: [BUG-318]
---
Security: a revision given to urzua has to mean one thing. git takes a short name such as `origin/main` as a tag or a local branch of that name before the remote branch, so `check --base origin/main` could compare with another commit than the branch it was meant for and judge less than the change. A short name that more than one ref answers to, or a ref and an abbreviated commit id, is now refused (exit 2) wherever they point; the error lists them and the full name to pass. This holds for every command and hook that takes a revision.

A full ref (`refs/remotes/origin/main`) and a whole commit id always mean what they say. Use one of them in scripts and workflows.
