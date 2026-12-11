---
default: patch
closes: []
---

`urzua roadmap --ref` and `urzua board --ref` name the revision when it holds no `.urzua/config.yaml` (`revision <rev> has no .urzua/config.yaml`), instead of a temporary path that no longer exists.
