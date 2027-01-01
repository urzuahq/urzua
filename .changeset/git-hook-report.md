---
default: minor
closes: [MILE-321, MILE-368]
---
A git hook that blocks a commit or push prints the check's own JSON report on one line of stderr, and nothing else. It is the compact form, with the findings that block first, unless the hook's arguments name a `--form`. The count, the list of findings in prose, the `suggested:` line and the closing line are gone: read `findings` and `next_action` from the report. `hooks.print_success: true` prints the report of a clean run the same way, in place of `no blocking findings`. In `urzua hooks verify --run`, `urzua_output` holds the reports the hook printed, as objects, where it held lines of text. An installed hook does not need to be written again.
