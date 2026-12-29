---
default: patch
closes: [BUG-329]
---
When a command that writes records was killed, the next one says what happened. The lock file `.urzua/cache/fix.lock` now records the command, its process id, when it started and when it took the lock. The refusal gives them and says whether that process still runs. If it does not, it names the file to remove and the command to run again to finish the change. Until now it said only that another `urzua fix --apply` may be running, whichever command it was. A lock left by an older urzua gets its own message. No command removes another's lock.

A temporary file that a killed command left beside a record is removed by the next locked command that writes in that folder, and named in a `temporary-removed` notice. It is removed only when its process is certainly gone, which only Linux can tell. `check` warns with `temporary-tracked` when git tracks or has staged such a file.
