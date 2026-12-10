---
default: patch
closes: [BUG-200]
---

`urzua explain --type` and `--types` now place the keys that follow a double-quoted flow string holding an escaped quote (`"a\"b"`) on their own lines instead of their parent's.
