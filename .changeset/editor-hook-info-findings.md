---
default: patch
closes: [BUG-240]
---

The editor hook now lists `info` findings under their own heading, "Info (reported, never blocking)", instead of under "Warnings". An edit whose only findings are `info` returns the `allow` verdict rather than `allow-with-warnings`, so a rule kept at `info` on purpose no longer reads as something to act on.
