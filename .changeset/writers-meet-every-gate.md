---
default: minor
closes: []
---

# Update if you use `authority`: a command that writes a record, an index, a page or the configuration now meets every gate that covers the file

In 0.5.6 and earlier, an urzua command could write a file that a path gate protects, or move a record to a gated status, when the file was reached through a link, when the command ran with another `--config`, when a page was written with `--out`, or when `new` made a record whose first status is gated. Update to this version.

A pull request check that runs `urzua check --base` with `diff.decider-required` on, and is given `--actors`, still reported such a change to a file in the repository. Without that rule, a change under a path gate was not reported. If you don't run that rule, review past changes to the files your gates cover.

- **A command that writes a record, an index, a page or the configuration** judges the path gates on the path as named and on the file it leads to with symbolic links followed, and writes nothing outside the repository through a link of the repository.
- **With `--config <other>`**, such a command meets the path gates of that configuration and those of the repository's `.urzua/config.yaml`.
- **Every command that writes a record** asks the status gates of `.urzua/config.yaml` when the write changes the status or makes a record, reading the status as that configuration does. A write that keeps the status passes. `fix --conflicts` is not asked, since it takes the status one side of the merge decided.
- **`init --config <other>`** meets the same gates for the configuration, the templates and the folders, and writes all of them or none.
- **`migrate config`** takes `--actor`, so that a person in the gate's group can upgrade a configuration that is itself under a path gate: `--actor human`, with a login `gh` verifies.
- **`board` and `roadmap --format html`** judge the path gate on the page's file, `--out` or the default, and replace the file whole. `roadmap --repo` meets the gates of each repository it reads.

These are refused, and were not before:

- **Any write of such a command in the repository while `.urzua/config.yaml` does not load**, one with a key from a newer urzua included: repair it, or upgrade urzua.
- **The same while git tracks `.urzua/config.yaml` and it is not in the working tree**, or while `.urzua` is a file or a link to nothing: restore it with the command in the message, or commit its deletion. A sparse checkout that leaves `.urzua` out is refused too: include `.urzua` in it. `init` may make it again where the gates of the tracked copy allow.
- **`new` for a type whose first status is gated** in `.urzua/config.yaml`, since `new` takes no actor.
- **A record text whose status can no longer be read**, where the type has a status gate.
- **A page of `board` or `roadmap --format html` on a file under a path gate**, `--out` or the default one.
- **`--out` through a link of the repository that leads outside it, and a default page that is itself a link.**
- **`migrate config` on a `.urzua/config.yaml` that links to a file outside the repository**: name that file with `--config`. A file named with `--config` inside the repository meets the gates of `.urzua/config.yaml` too.
- **A linked `.urzua/cache`**, or a link in place of the lock or the override log: urzua never writes its own files through one. `board` and `roadmap --format html` without `--out` are refused, and `fix`, `reverify`, `supersede` and `migrate` with `--apply` stop and name the link: remove it.
- **A write of such a command inside a git directory**, a separate one or a submodule's included.

A repository with no `.urzua/config.yaml`, in the working tree or tracked, or one with no gate, meets no gate it did not before, and a file outside the repository is under none.
