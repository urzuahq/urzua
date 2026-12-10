---
default: minor
closes: []
---

`authority.gates` takes a creation gate, `{type, created, by}`: a record of that type that a pull request adds, whose named fields hold matching values (a whole value or a glob), needs a decider under `diff.decider-required`, reported as `gated-creation-without-decider`. For example, `{type: waiver, created: {Rule: status.delivery-agreement, Scope: ["docs/bugs/**", "*"]}, by: maintainers}` makes every new waiver of that rule on a bug the maintainer's to approve. An edit in place or a rename is not gated; a record whose base copy cannot be read is treated as new. The editor hook does not read creation gates.
