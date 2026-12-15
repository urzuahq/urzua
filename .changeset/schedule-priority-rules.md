---
default: minor
closes: [MILE-430]
---
A record type's `schedule` takes two opt-in keys. `require_priority: [<status>, ...]` makes `schedule.priority-missing` report a record at one of those statuses whose priority is missing or blank, a placeholder, or pending, each worded apart. `max_in: {<priority value>: <n>, ...}` makes `schedule.priority-cap` report one finding when more than `n` records that are not done hold that priority value, naming the count, the cap and the records. Both report at `warn` once declared, and a repository sets another level under `rules:`; with neither key, nothing is examined. The load refuses a status the type does not declare, a value missing from `priority_order`, a cap below 1, or either key without `priority`.
