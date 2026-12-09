---
default: minor
closes: [MILE-366]
---

`urzua harness record` prints one JSON report and writes nothing on stderr. The report carries `status`, `schema_version` and the `next_action` keys, the reports of the commands the step ran in `reports`, the record's path in `record`, and the `Re-pin:`, `Pinned:` and `Re-verified:` lines for the pull request body in `pull_request_lines`, with `review`, `message` and `problems` beside them. A refused step is `status: not-run` with `error` and `error_kinds`, exit 2 (it was exit 1 with text on stderr). The installed `/repin`, `/reverify`, `/done`, `/amend` and drafting commands read the report; run `urzua harness update` to pick them up.
