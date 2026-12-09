---
default: minor
closes: []
---

`urzua init --types skill` and `--types command` write two new built-in profiles. A `skill` is a folder read from `SKILL.md` whose `name` is its id, matches `^[a-z0-9]+(-[a-z0-9]+)*$`, holds at most 64 characters and equals the folder name, with a `description` of at most 1024 characters and no markup tag. A `command` is one markdown file named by its `name`, with a required `description`. Both are written out as ordinary `record_types` entries; pass `--name` to `urzua new` for either.
