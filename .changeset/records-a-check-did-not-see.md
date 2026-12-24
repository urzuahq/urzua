---
default: patch
closes: [BUG-320, BUG-321]
---
`check --base` no longer passes over records in silence:

- A committed record that git was told to leave out of the checkout, as a sparse checkout does, is refused (exit 2) in a local run too. The error names the record and `git sparse-checkout disable`.
- A change that makes a directory of records a submodule or a symbolic link gets a `record-directory-replaced` warning notice with the directory and how many records it held.
