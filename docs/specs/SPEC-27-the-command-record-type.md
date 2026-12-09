---
Stable-Id: 01M9E22DFNKMMFBZ8MSWRRKZ0J
Status: Draft
Date: 2026-12-09
Version: '0.1'
Author: beauwilliams
Subject: The command record type
---
# SPEC-27 — The command record type

## Purpose

A `command` is one agent command file: a markdown file whose frontmatter describes the command and
whose body tells the agent what to do. This repository's commands under `.claude/commands/` and
`plugins/claude-code/commands/` are edited by agents, and nothing checked them (`RFC-52`, Dogfood).
Declaring them as a record type puts them under `urzua check`: each needs a `description`, may carry
only the fields declared, and is named by its file. The type is built from configuration alone: a
file layout, an id taken from the file name (`RFC-54`, `ADR-112`) and a declared field list. The
engine has no knowledge of the name `command`; `urzua init --types command` (`SPEC-5`) writes the
same shape for any repository.

## Schema

```yaml
record_types:
  command:
    dir: ".claude/commands"
    extra_dirs: ["plugins/claude-code/commands"]
    prefix: "COMMAND"
    spec: "SPEC-27"
    identity: {from: name}
    required_fields: ["description"]
    header_shape: "yaml-frontmatter"
    known_fields: ["argument-hint"]
    pointer_fields: []
    narrative_fields: []
```

| Field | Values | Notes |
|---|---|---|
| `description` | Free text | Required. What the command does; the agent shows it when listing commands. |
| `argument-hint` | Free text | Optional. The arguments the command takes, such as `<record path>`. |

The id is the file name without `.md`, referenced as `COMMAND-<name>` (`COMMAND-done`). A command has
no `Status`, no `Stable-Id` and no revision log: it is current truth, edited in place, and its history
is the git log.

The same command can be kept in both directories: `.claude/commands/` is what this repository's own
sessions load, and `plugins/claude-code/commands/` is the published plugin. A copy in both is an
`identity.collision` finding, and each such pair is waived with that reason (decision 2162), so a
new copy is noticed when it appears.

## What's deliberately not built

- No rule compares the two copies of a command. The pair is waived, not checked for equal content;
  whether copies may drift is left until one does.
- No `name` field equal to the id. These command files carry none, and the file name is the name.

## References

- `RFC-52` (skill and command linting), `RFC-54` and `ADR-112` (ids from file names), `MILE-402`.
- `SPEC-5`, the `command` profile of `urzua init`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial spec. **Why:** decision 2163 (org status page, 2026-12-09), the maintainer's answer: "a: yes, write a command spec". | **structural** |
