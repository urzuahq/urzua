---
default: patch
closes: [BUG-320, BUG-321, BUG-323]
---
`check --base` no longer passes over records in silence:

- A committed record that is missing because git was told to leave it out of the checkout, as a sparse checkout does, or to take it as unchanged, is refused (exit 2) in a local run too. The error names the record and the git command that puts it right.
- A change that makes a directory of records a submodule or a symbolic link gets a `record-directory-replaced` warning notice with the directory and how many records it held.

A refusal for files that are not as committed gives each reason once, with five files named and the rest counted.

`urzua new` sees the numbers taken on other branches when the record directory's name holds a space followed by the word `tree`, as `my tree` does, or a line break.
