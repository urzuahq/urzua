---
default: minor
closes: []
---

`claim.status-agreement` takes an optional `trailers` list: commit-message trailer keys a repository declares as claims. Under `check --base`, a commit whose declared trailer names a record that is not at a closing status is a finding. None declared reads no commit message.
