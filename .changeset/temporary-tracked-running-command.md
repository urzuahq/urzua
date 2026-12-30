---
default: patch
closes: []
---
`check`'s `temporary-tracked` warning now says to make sure that no urzua command is running before you take the file out of git and delete it. `git add -A` during a write can stage the file of a command that is still running, and the warning called every such file one that a stopped command had left.
