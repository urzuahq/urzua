---
default: patch
closes: []
---

`urzua fix --help` now describes what `fix` applies: the `Embodiment` and `Status` repairs, the missing inverse of a relation, and the `--rebaseline`, `--pin`, `--conflicts` and `--from-commit` modes. It no longer says tier 1 is the only repair and `--rebaseline` the only other mode. The refusal of `--reason` on a run that records none now names `--rebaseline`, `--pin` and `--from-commit` as the modes that take one, instead of saying only `--rebaseline` does and a Tier 1 repair records no reason.
