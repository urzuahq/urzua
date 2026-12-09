---
default: minor
closes: []
---

A record type can declare `layout: folder` with `entry: <file name>` to make each record a folder: a folder in the type's `dir` (or beneath it, with `recursive`) that holds the entry file is one record, read from that file, and every other file in it is an attachment. The record's id is read from the folder name, numbered (`skills/SK-7-pdf/SKILL.md` is `SK-7`) or, with `identity: {from: name}`, the name itself (`SK-pdf`); pointers, `urzua graph`, `urzua explain`, the editor hook and the duplicate-id check read it like any record, and `urzua new` writes `<dir>/<name>/<entry>`. Three rules run once a type declares the layout: `folder.entry-missing` names a folder lacking the entry file, `folder.attachment-missing` a markdown link to a file in the folder that is not there, and `folder.attachment-unreferenced` (a warning) an attachment nothing in the folder links or names. `check` reports `examined.attachments`. A configuration that declares no folder layout reads as before.
