---
default: patch
closes: [BUG-255]
---

`urzua check --stdin-path <path> --at <rev>` no longer runs a program the judged commit carries. The repository's `core.fsmonitor`, filter drivers (smudge, clean, process) and diff drivers are turned off for every git command run inside the temporary checkout, so a relative command path in your config can no longer resolve to a script in the commit being judged. Files under `--at` are read as committed, without smudge filters: an LFS-tracked file is read as its pointer.
