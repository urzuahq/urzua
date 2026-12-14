---
default: minor
closes: [MILE-428]
---

The session-start line that says the installed bundle is newer than the running binary can now be turned off with `harness.version_notice: false` (it stays on by default), and a repository can set `harness.update_command` (for example `make urzua-install`) so the line tells an agent exactly what to run: "update urzua: run `make urzua-install`". Without it the line reads "update urzua" as before.
