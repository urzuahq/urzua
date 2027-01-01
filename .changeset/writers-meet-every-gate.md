---
default: minor
closes: []
---

# Every write meets the gates of the repository's own configuration, pages included

- **With `--config <other>`**, a command that writes a file in the repository meets the path gates of that configuration and those of the repository's `.urzua/config.yaml`; `fix` and `supersede` meet its status gates too. When `.urzua/config.yaml` exists and does not load, the write is refused with the reason. A repository with no `.urzua/config.yaml`, or one with no gate, sees no change, and a file outside the repository is under no gate.
- **`init --config <other>`** meets the same gates for the configuration, the templates and the folders, and writes all of them or none.
- **`migrate config`** refuses a `.urzua/config.yaml` that links to a file outside the repository: name that file with `--config`. A file named with `--config` inside the repository meets the gates of `.urzua/config.yaml` too.
- **`board` and `roadmap --format html`** judge the path gate on the page's file, `--out` or the default, and refuse a link of the repository that leads outside it. They replace the file whole. `roadmap --repo` meets the gates of each repository it reads.
- **No command writes inside a git directory**, a separate one or a submodule's included.
- **urzua's own files**, the lock, the files under `.urzua/cache` and the override log, are never written through a link. With a linked `.urzua/cache`, `fix`, `reverify`, `supersede` and `migrate` with `--apply` stop and name the link: remove it.
