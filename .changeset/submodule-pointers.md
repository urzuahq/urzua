---
default: patch
closes: [BUG-315]
---
Submodule pointers are read whatever `.gitmodules` or the repository's git configuration says about showing the submodule, so a path gate and every `check --base` rule sees a moved pointer. Other git settings that alter what urzua reads (`diff.relative`, `diff.renames`, `core.quotePath`, `blame.ignoreRevsFile`, and diff attributes and drivers in the amendment check) no longer change the result.
