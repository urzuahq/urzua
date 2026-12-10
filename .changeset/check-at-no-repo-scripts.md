---
default: patch
closes: [BUG-255]
---

`urzua check --stdin-path <path> --at <rev>` no longer runs a program the judged commit carries. The repository's `core.fsmonitor`, filter drivers (smudge, clean, process) and diff drivers are turned off for every git command run inside the temporary checkout, including drivers defined only in worktree-specific config, so a relative command path in your config can no longer resolve to a script in the commit being judged. A driver whose name contains `=` or bytes that are not UTF-8 is turned off too, and the settings win over any inherited from a parent `git -c` (a hook or an alias), including drivers defined only there. This needs git 2.31 or later: with an older git, or if the drivers cannot be listed, the run stops instead of continuing with them on. Files under `--at` are read without smudge filters (an LFS-tracked file is read as its pointer), while line-ending attributes still apply, so pins are judged on the same bytes as a plain `check`.
