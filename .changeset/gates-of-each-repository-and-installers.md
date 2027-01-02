---
default: minor
closes: []
---

# The harness and hook installers, and a file in another repository, meet the gates that cover the file

- **`harness install`, `update` and `uninstall`, and `hooks install` and `uninstall`** ask the path gates about every file they write or remove, before they change the first. They take `--actor`: a person in the gate's group runs them with `--actor human` and a login `gh` verifies. A file that is already as it should be is not asked about, and neither are the hooks in git's own folder.
- **A file named with `--config` or `--out` in another git repository** meets the path gates and the status gates of that repository's `.urzua/config.yaml`, as it would for a command run there.
- **A file in a repository nested in another one** (a submodule, a worktree, a clone) meets the gates of both.

These are refused, and were not before:

- **An installer run that changes a file under a path gate without `--actor human` and a login in the gate's group**, a dry run included. If a job runs `urzua harness update` or `urzua hooks install` with nobody attesting, check that no gate covers the files it changes, such as `.claude/`, `.urzua/harness.lock` or the folder `hooks.path` names.
- **An installer run while `.urzua/config.yaml` does not load, or is tracked by git and not in the working tree**, when it has a file to change.
- **A write through a link that leads out of the repository** by `harness install`, `update` or `uninstall`.
- **`--config` or `--out` on a file under a gate of another repository, or in one whose `.urzua/config.yaml` does not load or is tracked and gone.** A file in no repository stays yours to write.
