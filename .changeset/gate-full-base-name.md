---
default: patch
closes: []
---
The gate action passes the base branch to `urzua check --base` by its full name, `refs/remotes/origin/<branch>`, so a tag or a branch with the short name cannot stop a pull request run, and the base is the right one with an older `version` too.
