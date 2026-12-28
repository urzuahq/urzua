---
default: patch
closes: [MILE-445]
---
`urzua judge` takes about half the time on an allowed record edit and about a third less on a refused one: it runs the check once and gives both the verdict and the findings from it. The editor hook is a little faster on a record edit too, because the checks of one edit share one loaded corpus. On records that nothing else is changing, the output and the exit codes are the same. While another program is writing, 0.5.3 could refuse an edit with an empty list of findings, or name in the verdict a finding that the list did not have (53 and 77 of 300 test runs); neither happened in 300 runs of this version.
