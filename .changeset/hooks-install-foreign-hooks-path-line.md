---
default: patch
closes: [MILE-220]
---

`urzua hooks install` now says how to keep a `core.hooksPath` it did not set: besides the `git config` command a person may run to point the clone at `hooks.path`, the refusal gives the line to add at the top of the pre-commit and pre-push hooks in the directory that value names. The pre-commit framework stanza in `docs/reference/ci.md` is now checked by a test to be exactly the one `install` writes, and run under the real framework whenever `pre-commit` is installed.
