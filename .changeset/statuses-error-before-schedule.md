---
default: patch
closes: [BUG-304]
---
A mistake in a record type's `statuses` block is reported as that. When the type also declared `schedule.require_priority`, the configuration was refused with a false error that the schedule lists a status that is not declared. An older urzua that meets a newer `statuses` key names the key too.
