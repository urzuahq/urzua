---
default: minor
closes: [MILE-443]
---
Every `diff.decider-required` finding of `check --base` carries `needs`: the decider group that must approve the change, its logins, and the full id of the commit the `authority` table was read from. It is the object `urzua judge` prints on `status.decider-group-needed`. It is left out where no commit holds the table that was judged, such as one with an uncommitted edit. No severity, message or exit code changes.
