---
default: patch
closes: []
---
`urzua harness` knows an edit hook that was handed over to agent-harness-kit. When the edit entry in the settings file is the one `agent-harness-kit settings claude-code` prints, `harness status` shows it as `handed-over` and exits 0, `harness install` and `harness update` leave it alone and do the rest, and `doctor` and the session-start check have no complaint. An entry whose fallback is not this urzua's own command, or whose timeout is too short, is still drift, and the report says what to put in its place.
