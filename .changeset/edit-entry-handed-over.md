---
default: patch
closes: []
---
`urzua harness` knows an edit hook that was handed over to agent-harness-kit. When the edit entry in the settings file is exactly the one that `agent-harness-kit settings claude-code` of a version known to this urzua prints (0.2.0 and the form after it), `harness status` shows it as `handed-over` and exits 0, `harness install` and `harness update` leave it alone and do the rest, and `doctor` and the session-start check have no complaint. Any other entry that calls the kit is still drift, and the report says what to put in its place. A newer kit whose entry has changed needs an urzua release that knows it first.
