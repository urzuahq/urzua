---
default: minor
closes: [MILE-410]
---

# `urzua roadmap --repo` merges several repositories' roadmaps

`urzua roadmap --repo <path>` (repeatable, with JSON, `--format html` and `--serve`) reads each repository under its own configuration and merges them into one roadmap. Every id is qualified by the repository's directory name (`alpha:MILE-1`), each record carries its `repository`, and the roadmap reports `repositories` with the records examined and the open work of each. A dependency written `<name>:<id>` resolves to that record in a repository that is read, and orders waves, the ready set, the critical path and what a record blocks across them; a citation of a repository that is not read, or of a record it lacks, stays an `unresolved-claim` note. Two repositories with one directory name are a usage error. Without `--repo` the output is unchanged.
