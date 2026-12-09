---
default: minor
closes: []
---

A record type can declare `identity: {from: name}` to take each record's id from its file name, with no number: `cmds/done.md` of a type whose prefix is `CMD` is `CMD-done`. Pointer and narrative fields resolve such an id and `urzua graph` shows the edge; one name in two of the type's directories is an `identity.collision`; `identity.field` names a header field that must equal the name, reported by `filename.title-consistency`. `urzua new <type> <title> --name <name>` writes `<name>.md` without a number (without `--name` the name is derived from the title and the report says so), and refuses a name the type already holds. When a type declares name ids, `urzua explain` reports a record's `record_id` and `check` reports `examined.name_ids`. A configuration that declares none reads as before.
