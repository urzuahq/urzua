---
default: patch
closes: [MILE-387]
---

`urzua doctor` now warns when a workflow opens pull requests under an App token or the workflow's own token while `authority` declares gates and `evidence` accepts only `pr-author`. A gated change in such a pull request can never be cleared by a decider's approval. The warning names the workflow file, job and step, and both remedies: add `pr-approver` to `evidence`, or open those pull requests under a person's identity. It reads only files in the repository.
