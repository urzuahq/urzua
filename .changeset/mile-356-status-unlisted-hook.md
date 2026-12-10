---
default: patch
closes: []
---

`urzua harness status` now reports a hook entry the current bundle wants but `.urzua/harness.lock` does not list: `missing` when settings do not wire it, `modified` when they wire a body other than the bundle's. The session-start check also names a wired entry the lock does not list when its body differs ("hash differs"). A repository installed before a release that adds a hook entry therefore sees `status` exit 1 until `urzua harness install` or `update` runs.
