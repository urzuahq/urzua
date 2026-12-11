---
default: minor
closes: [MILE-227]
---

#### Breaking: `urzua audit` is removed; run `urzua check`

`urzua audit` has been a deprecated alias of `urzua check` since 0.4.0 and is now an unknown command: it exits 2 with a `not-run` report whose `error` says `audit` was removed and to run `urzua check`. `check` reports exactly what the alias reported, minus its deprecation notice; `urzua check --rules pointer.resolution,relation.supersession-reciprocity` gives the narrower report `audit` gave before the alias. `urzua describe` and `urzua --help` no longer list `audit`, and `hooks.pre-commit` and `hooks.pre-push` in a configuration may name only `check`, so a hook that ran `audit` now is refused with that message: change it to `check`.
