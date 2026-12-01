---
default: patch
closes: [BUG-247]
---

`diff.decider-required` now counts an approving review by a decider by default. With `authority.evidence` not declared, a gated change is cleared by the pull request's author or by a current approver in the gate's group (`[pr-author, pr-approver]`). Before, only the author counted, so a pull request an App or bot opened could not change a gated path, the authority table included, however a decider reviewed it. An approval given in the agent session still gates only that session; CI reads the host's review. To keep authorship alone, declare `evidence: [pr-author]`.
