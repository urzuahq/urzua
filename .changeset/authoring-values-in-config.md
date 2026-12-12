---
default: minor
closes: []
---

The values `urzua waive` and `urzua migrate filenames` carried in code are now read from configuration, each defaulting to what it was, so an existing configuration behaves as before. `waive` takes `title_max_chars` (a draft's title cut, 100; at most 200, so the file name fits), `retakes` (numbers taken again after another file claimed one, 5) and `findings_heading` (the heading over a draft's findings, `Findings`); `migrate` takes `max_scanned_bytes` (the largest file read for citations, 2 MiB), and `urzua migrate filenames` now lists every tracked file it did not search for citations, with a reason (`over-limit`, `unreadable`, `not-utf8`, `not-a-file`), under `unscanned` and in a warning notice, since a record it renames may be cited there; and `new.stale_lock_seconds` (5) sets how long a lock file with no holder may sit before a waiting `urzua new` takes it as left behind. `SPEC-3` lists the authoring values that stay fixed, with their reasons: the date format, the `refs/urzua/pr` namespace and the wording `reverify` writes and parses back.
