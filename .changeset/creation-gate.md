---
default: minor
closes: []
---

`authority.gates` takes a creation gate, `{type, created, by}`: a record of that type that a pull request adds, whose named fields hold matching values (a whole value or a glob), needs a decider under `diff.decider-required`, reported as `gated-creation-without-decider`. For example, `{type: waiver, created: {Rule: status.delivery-agreement, Scope: ["docs/bugs/**", "*"]}, by: maintainers}` makes every new waiver of that rule on a bug the maintainer's to approve. A waiver edited in place, or renamed, so that it newly matches is gated the same way; an edit of one that already matched (extending its `Expires`) is not. A record whose base copy cannot be read is treated as new, and a field is matched against every spelling of its name, so a waiver carrying both `rule:` and `Rule:` cannot slip past. The rule's `info` notice says how many records each creation gate examined and matched. The editor hook does not read creation gates.
