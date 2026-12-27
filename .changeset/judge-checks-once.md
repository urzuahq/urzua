---
default: patch
closes: [MILE-445]
---
`urzua judge` takes about half the time on an allowed record edit and about a third less on a refused one: it runs the check once and gives both the verdict and the findings from it. The editor hook is a little faster on a record edit too, because the checks of one edit share one loaded corpus. No output or exit code changes.
