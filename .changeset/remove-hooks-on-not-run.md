---
default: minor
closes: []
---
The `hooks` configuration key that chose what a hook does when urzua cannot run, and its environment variable `URZUA_HOOKS_ON_NOT_RUN`, are gone, and `urzua hooks run` no longer exits 3. A hook that cannot run urzua (not installed, cannot start, dies without a report, or answers `not-run`) always prints the contract's `not-run` report and lets the commit or push through; nothing turns that into a block, and a blocking finding still blocks (`ADR-107` item 2, kept by `ADR-114` item 1, and the agent CLI contract's RFC-9 section 4). A configuration that still names the key is refused as an unknown key under `hooks` (exit 2): delete it. `urzua hooks status` no longer reports `stale-policy`; a hook block or framework stanza written by an earlier urzua is `stale-block`, and `urzua hooks install` rewrites it.
