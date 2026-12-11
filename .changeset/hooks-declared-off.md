---
default: minor
closes: []
---

A repository that does not wire a git hook can say so: `hooks: {pre-push: off}` (or `{managed: off}`). `urzua doctor` then stops warning that the pre-push hook is missing, `urzua hooks install` writes nothing for it, `urzua hooks verify --run` does not run it, and `urzua hooks run pre-push` says the hook is off instead of doing nothing.
