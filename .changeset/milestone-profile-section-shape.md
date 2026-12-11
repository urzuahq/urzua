---
default: patch
closes: []
---

`urzua init --types milestone` no longer enables `section.shape`. The rule judges only a required section that declares a `shape`, which no built-in profile writes, so it examined no record and `check` reported `config.scope-matches-nothing` on the config `init` had just written. The rule now reads its own declaration, so a configuration that declares `sections.required` without a `shape` is not given it.
