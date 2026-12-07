---
default: minor
closes: [MILE-359]
---

Every JSON report now carries `schema_version`, the integer `1`, beside the `next_action` keys: every command's report, a `not-run` report, a panic's report and each `urzua mcp` tool result. It is raised only when one of a report's existing keys changes meaning, never for a key added, so a consumer can tell which meaning the keys it reads have. No existing key changes. `urzua describe` is not a report and carries none.
