---
default: major
closes: []
---
**Breaking: `hooks.on_not_run` is removed; delete it from `.urzua/config.yaml`.** A configuration that still names it is refused as an unknown key (exit 2). Its environment variable `URZUA_HOOKS_ON_NOT_RUN` is gone too, and `urzua hooks run` no longer exits 3. A hook that cannot run urzua (not installed, cannot start, dies without a report, or answers `not-run`) always prints the contract's `not-run` report and lets the commit or push through; nothing turns that into a block, and a blocking finding still blocks (`ADR-107` item 2, kept by `ADR-114` item 1, and the agent CLI contract's RFC-9 section 4). `urzua hooks status` no longer reports `stale-policy`; a hook block or framework stanza written by an earlier urzua is `stale-block`, and `urzua hooks install` rewrites it.
