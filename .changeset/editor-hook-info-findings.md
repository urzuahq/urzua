---
default: patch
closes: [BUG-240]
---

The editor hook now lists `info` findings under their own heading, "Info (reported, never blocking)", instead of under "Warnings", so a rule kept at `info` on purpose no longer reads as something to act on. The verdict is unchanged and the agent still sees the finding.
