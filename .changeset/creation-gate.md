---
default: minor
closes: []
---

`authority.gates` takes a creation gate, `{type, created, by}`: a record of that type that a pull request adds, whose named fields hold matching values (a whole value or a glob), needs a decider under `diff.decider-required`, reported as `gated-creation-without-decider`. For example, `{type: waiver, created: {Rule: status.delivery-agreement, Scope: ["docs/bugs/**", "*"]}, by: maintainers}` makes every new waiver of that rule on a bug the maintainer's to approve. Any change to a record whose head copy matches is gated the same way, whether it was edited or renamed into a match or already matched (extending a waiver's `Expires`, rewording its `Reason`); deleting one is not gated, since that brings its finding back. A record whose base copy cannot be read is treated as new, and a field is matched against every spelling of its name, so a waiver carrying both `rule:` and `Rule:` cannot slip past. The rule's `info` notice says how many records each creation gate examined, matched and gated (as new, changed into a match, or changed while matching). The editor hook does not read creation gates.
