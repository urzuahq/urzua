---
default: minor
closes: []
---

# `urzua roadmap --format html`

`urzua roadmap --format html` writes the roadmap as one self-contained page: each wave in order with every record's status, priority, target and estimate, the ready set by group, the critical path and what is blocked, with a record whose declared target has passed marked `past target`. `--out <path>` chooses the file (default `.urzua/cache/roadmap.html`); `--serve`, with `--port` and `--allowed-host`, serves it at 127.0.0.1 the way `urzua board --serve` does. JSON stays the default.
