---
default: minor
closes: [MILE-428]
---

The session-start line that says the installed bundle is newer than the running binary can now be set to `off`, `info` (told to the agent alone, uncounted) or `warning` (the default, as before) with `harness.guardrails.session-start.output.version`, and a repository can set `harness.update_command` (for example `make urzua-install`) so that line and `urzua harness status` tell an agent exactly what to run: "update urzua: run `make urzua-install`". Without it the wording is unchanged. Only a binary with this change reads the keys; an older one reports them as unknown.
